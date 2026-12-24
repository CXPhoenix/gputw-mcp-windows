//! Lists the running `--stdio` connections of this Windows session. No secrets.
//!
//! Each connection describes itself in a small named shared-memory section that Windows
//! removes with the process. Files and the registry would not do: when a packaged (MSIX)
//! client such as Claude Desktop starts the launcher, Windows can redirect both to a copy
//! that only that client's processes see.

use crate::instance;
use crate::keys::name::KeyName;
use crate::keys::resolve::KeySource;
use crate::shared_memory;
use crate::win::Handle;
use std::io;
use std::mem::size_of;
use std::sync::atomic::{AtomicU16, AtomicU64, Ordering};
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_INVALID_PARAMETER, FILETIME, INVALID_HANDLE_VALUE,
    WAIT_TIMEOUT,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, WaitForSingleObject, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SYNCHRONIZE,
};

const MAX_TEXT: usize = 64;
/// Room for the client, key and source, each at most `MAX_TEXT` characters.
const RECORD_UNITS: usize = 512;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Connection {
    pub pid: u32,
    pub created: u64,
    pub client: String,
    pub key: Option<KeyName>,
    pub source: KeySource,
}

/// One section per connection, so nothing has to be locked or cleaned up.
fn section_name(suffix: &str, pid: u32) -> String {
    format!("Local\\GPUtwMcp.Connection{suffix}.{pid}")
}

pub fn is_bidi_control(c: char) -> bool {
    matches!(
        c,
        '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
    )
}

pub fn sanitize(text: &str) -> String {
    text.chars()
        .filter(|&c| !c.is_control() && !is_bidi_control(c))
        .take(MAX_TEXT)
        .collect()
}

pub fn count_for(connections: &[Connection], name: &KeyName) -> usize {
    connections
        .iter()
        .filter(|connection| connection.key.as_ref() == Some(name))
        .count()
}

/// What a connection publishes. The other side is another process, so every access is atomic.
#[repr(C)]
struct Record {
    /// This process's creation time, written last: zero until the text is complete.
    created: AtomicU64,
    /// `client`, `key` and `source` as UTF-16 lines, ending in NUL.
    text: [AtomicU16; RECORD_UNITS],
}

// Atomics only.
unsafe impl shared_memory::Record for Record {}

/// Keeps this connection listed until it is dropped or the process ends.
pub struct Registration {
    _section: Handle,
}

pub fn register(key: Option<&KeyName>, source: KeySource) -> io::Result<Registration> {
    let client = parent_process_name().unwrap_or_default();
    register_in(&instance::suffix()?, &client, key, source)
}

/// Lists this process as `client` instead of naming the program that started it.
pub fn register_as(
    client: &str,
    key: Option<&KeyName>,
    source: KeySource,
) -> io::Result<Registration> {
    register_in(&instance::suffix()?, client, key, source)
}

fn register_in(
    suffix: &str,
    client: &str,
    key: Option<&KeyName>,
    source: KeySource,
) -> io::Result<Registration> {
    let pid = std::process::id();
    let Liveness::Alive(created) = process_liveness(pid) else {
        return Err(io::Error::other("cannot read this process's creation time"));
    };
    let (section, view) = shared_memory::create::<Record>(&section_name(suffix, pid))?;
    let text = format!(
        "{}\n{}\n{}",
        sanitize(client),
        key.map_or("", KeyName::as_str),
        source.as_str()
    );
    let record = view.record();
    shared_memory::store_text(&record.text, &text);
    record.created.store(created, Ordering::Release);
    Ok(Registration { _section: section })
}

pub fn list() -> io::Result<Vec<Connection>> {
    list_in(&instance::suffix()?)
}

fn list_in(suffix: &str) -> io::Result<Vec<Connection>> {
    let mut connections: Vec<Connection> = processes()?
        .iter()
        .filter_map(|process| read(suffix, process.th32ProcessID))
        .collect();
    connections.sort_by_key(|connection| connection.created);
    Ok(connections)
}

fn read(suffix: &str, pid: u32) -> Option<Connection> {
    let view = shared_memory::open::<Record>(&section_name(suffix, pid)).ok()?;
    let record = view.record();
    let created = record.created.load(Ordering::Acquire);
    match process_liveness(pid) {
        Liveness::Alive(time) if time == created => {}
        // Access denied and similar: the section exists, so the process most likely does too.
        Liveness::Unknown if created != 0 => {}
        _ => return None,
    }
    let text = shared_memory::load_text(&record.text);
    let mut lines = text.split('\n').map(sanitize);
    let mut line = || lines.next().unwrap_or_default();
    Some(Connection {
        pid,
        created,
        client: line(),
        key: KeyName::parse(&line()),
        source: KeySource::parse(&line()).unwrap_or(KeySource::Unset),
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Liveness {
    /// Running, with this creation time, so a reused PID does not match.
    Alive(u64),
    /// No such process, or it has exited.
    Gone,
    /// The process could not be opened, for example because access was denied.
    Unknown,
}

/// Only "no such process" proves that a process is gone when `OpenProcess` fails.
fn liveness_after_open_error(code: u32) -> Liveness {
    if code == ERROR_INVALID_PARAMETER {
        Liveness::Gone
    } else {
        Liveness::Unknown
    }
}

pub fn process_liveness(pid: u32) -> Liveness {
    unsafe {
        let process = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            0,
            pid,
        );
        if process.is_null() {
            return liveness_after_open_error(GetLastError());
        }
        let alive = WaitForSingleObject(process, 0) == WAIT_TIMEOUT;
        let mut creation = FILETIME::default();
        let mut exit = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        let read = GetProcessTimes(process, &mut creation, &mut exit, &mut kernel, &mut user) != 0;
        CloseHandle(process);
        match (alive, read) {
            (false, _) => Liveness::Gone,
            (true, true) => Liveness::Alive(
                (u64::from(creation.dwHighDateTime) << 32) | u64::from(creation.dwLowDateTime),
            ),
            (true, false) => Liveness::Unknown,
        }
    }
}

fn processes() -> io::Result<Vec<PROCESSENTRY32W>> {
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        let mut processes = Vec::new();
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut more = Process32FirstW(snapshot, &mut entry) != 0;
        while more {
            processes.push(entry);
            more = Process32NextW(snapshot, &mut entry) != 0;
        }
        CloseHandle(snapshot);
        Ok(processes)
    }
}

/// The executable name of the MCP client that started this launcher.
fn parent_process_name() -> Option<String> {
    let processes = processes().ok()?;
    let find = |pid| processes.iter().find(|entry| entry.th32ProcessID == pid);
    let name = find(find(std::process::id())?.th32ParentProcessID)?.szExeFile;
    let end = name
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(name.len());
    Some(String::from_utf16_lossy(&name[..end]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(text: &str) -> KeyName {
        KeyName::parse(text).unwrap()
    }

    #[test]
    fn section_names_carry_the_test_group() {
        assert_eq!(section_name("", 42), r"Local\GPUtwMcp.Connection.42");
        assert_eq!(section_name(".t1", 42), r"Local\GPUtwMcp.Connection.t1.42");
    }

    #[test]
    fn published_text_is_sanitized() {
        assert_eq!(sanitize("co\u{202E}dex\n.exe\t"), "codex.exe");
        assert_eq!(sanitize(&"a".repeat(80)).len(), 64);
    }

    #[test]
    fn connections_are_counted_per_key() {
        let connection = |key: Option<&str>| Connection {
            pid: 1,
            created: 1,
            client: "codex.exe".into(),
            key: key.map(name),
            source: KeySource::Flag,
        };
        let all = [
            connection(Some("school")),
            connection(Some("school")),
            connection(None),
        ];
        assert_eq!(count_for(&all, &name("school")), 2);
        assert_eq!(count_for(&all, &name("lab")), 0);
    }

    #[test]
    fn only_a_missing_process_counts_as_gone() {
        assert_eq!(
            liveness_after_open_error(ERROR_INVALID_PARAMETER),
            Liveness::Gone
        );
        assert_eq!(
            liveness_after_open_error(windows_sys::Win32::Foundation::ERROR_ACCESS_DENIED),
            Liveness::Unknown
        );
        assert!(matches!(
            process_liveness(std::process::id()),
            Liveness::Alive(_)
        ));
        // PIDs are multiples of four, so this one never exists.
        assert_eq!(process_liveness(0xFFFF_FFF3), Liveness::Gone);
    }

    #[test]
    fn registrations_are_listed_until_dropped() {
        let suffix = format!(".unit-{}", std::process::id());
        assert!(list_in(&suffix).unwrap().is_empty());
        let registration =
            register_in(&suffix, "codex.exe", Some(&name("school")), KeySource::Flag).unwrap();
        let listed = list_in(&suffix).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].pid, std::process::id());
        assert_eq!(listed[0].client, "codex.exe");
        assert!(!parent_process_name().unwrap_or_default().is_empty());
        assert_eq!(listed[0].key, Some(name("school")));
        assert_eq!(listed[0].source, KeySource::Flag);
        // Other test groups do not see it.
        assert!(list_in(&format!("{suffix}-other")).unwrap().is_empty());
        drop(registration);
        assert!(list_in(&suffix).unwrap().is_empty());
    }

    #[test]
    fn records_of_another_process_or_unfinished_ones_are_ignored() {
        let suffix = format!(".unit-{}-stale", std::process::id());
        let _registration = register_in(&suffix, "", None, KeySource::Unset).unwrap();
        let (_section, view) =
            shared_memory::create::<Record>(&section_name(&suffix, std::process::id())).unwrap();
        // A reused PID has another creation time, and zero means still being written.
        for created in [1, 0] {
            view.record().created.store(created, Ordering::Release);
            assert!(list_in(&suffix).unwrap().is_empty(), "{created}");
        }
    }
}
