//! Each connection is a file named after its process, which keeps it locked.

use super::{describe, Connection};
use crate::clock::{Clock, SystemClock};
use crate::data::create_private;
use crate::keys::name::KeyName;
use crate::keys::resolve::KeySource;
use crate::unix::lockfile::{self, Lock, Owned};
use std::fs;
use std::io;
use std::path::PathBuf;
use std::time::Duration;

const LOCK_WAIT: Duration = Duration::from_secs(2);

/// Keeps this connection listed until it is dropped or the process ends.
pub struct Registration {
    _file: Owned,
}

fn folder(suffix: &str) -> io::Result<PathBuf> {
    let folder = lockfile::folder(suffix)?.join("connections");
    create_private(&folder)?;
    Ok(folder)
}

pub fn register_in(
    suffix: &str,
    client: &str,
    key: Option<&KeyName>,
    source: KeySource,
) -> io::Result<Registration> {
    let folder = folder(suffix)?;
    let _lock = Lock::acquire(&folder.with_file_name("connections.lock"), LOCK_WAIT)?;
    lockfile::sweep(&folder);
    let started = SystemClock.now();
    let text = format!("{started}\n{}", describe(client, key, source));
    let file = Owned::create(&folder.join(std::process::id().to_string()), &text)?;
    Ok(Registration { _file: file })
}

pub fn list_in(suffix: &str) -> io::Result<Vec<Connection>> {
    let mut connections: Vec<Connection> = fs::read_dir(folder(suffix)?)?
        .flatten()
        .filter_map(|entry| {
            let pid = entry.file_name().to_str()?.parse().ok()?;
            let text = lockfile::read(&entry.path())?;
            let (started, text) = text.split_once('\n')?;
            Some(Connection::parse(pid, started.parse().ok()?, text))
        })
        .collect();
    connections.sort_by_key(|connection| (connection.created, connection.pid));
    Ok(connections)
}

pub fn unix_seconds(created: u64) -> u64 {
    created
}

/// The name of the MCP client that started this launcher.
#[cfg(target_os = "linux")]
pub fn parent_process_name() -> Option<String> {
    let parent = unsafe { libc::getppid() };
    let name = fs::read_to_string(format!("/proc/{parent}/comm")).ok()?;
    Some(name.trim_end().to_owned())
}

/// The name of the MCP client that started this launcher.
#[cfg(target_os = "macos")]
pub fn parent_process_name() -> Option<String> {
    let mut name = [0u8; 256];
    let length =
        unsafe { libc::proc_name(libc::getppid(), name.as_mut_ptr().cast(), name.len() as u32) };
    let name = name.get(..usize::try_from(length).ok()?)?;
    (!name.is_empty()).then(|| String::from_utf8_lossy(name).into_owned())
}
