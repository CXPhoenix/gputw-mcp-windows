//! Each connection describes itself in a small named shared-memory section that Windows
//! removes with the process. Files and the registry would not do: when a packaged (MSIX)
//! client such as Claude Desktop starts the launcher, Windows can redirect both to a copy
//! that only that client's processes see.

use super::{describe, Connection};
use crate::clock::filetime_to_unix;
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

/// Room for the client, key and source, each at most `MAX_TEXT` characters.
const RECORD_UNITS: usize = 512;

/// One section per connection, so nothing has to be locked or cleaned up.
fn section_name(suffix: &str, pid: u32) -> String {
    format!("Local\\GPUtwMcp.Connection{suffix}.{pid}")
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

pub fn register_in(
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
    let record = view.record();
    shared_memory::store_text(&record.text, &describe(client, key, source));
    record.created.store(created, Ordering::Release);
    Ok(Registration { _section: section })
}

pub fn list_in(suffix: &str) -> io::Result<Vec<Connection>> {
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
    Some(Connection::parse(pid, created, &text))
}

pub fn unix_seconds(created: u64) -> u64 {
    filetime_to_unix(created)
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
pub fn parent_process_name() -> Option<String> {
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

    #[test]
    fn section_names_carry_the_test_group() {
        assert_eq!(section_name("", 42), r"Local\GPUtwMcp.Connection.42");
        assert_eq!(section_name(".t1", 42), r"Local\GPUtwMcp.Connection.t1.42");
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
