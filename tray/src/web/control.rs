//! Starts, stops and informs the web access process. For the manager and the CLI.

use super::Ended;
use crate::instance;
use crate::launch;
use crate::win::{event, shared, wide, Handle};
use std::io;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};
use windows_sys::Win32::System::Threading::{
    GetExitCodeProcess, OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE,
};

/// Long enough for the MCP server to be ended.
const STOP_LIMIT: Duration = Duration::from_secs(10);

/// Tells the process to end.
pub(super) fn stop_event(suffix: &str) -> io::Result<Handle> {
    shared(event(Some(&wide(&format!(
        "Local\\GPUtwMcp.WebStop{suffix}"
    ))))?)
}

/// Tells the process that the secret part of the URL has changed.
pub(super) fn renew_event(suffix: &str) -> io::Result<Handle> {
    shared(event(Some(&wide(&format!(
        "Local\\GPUtwMcp.WebRenew{suffix}"
    ))))?)
}

/// A web access process that this process started.
pub struct Running(Handle);

impl Running {
    /// Why it ended, or `None` while it runs.
    pub fn ended(&self) -> Option<Ended> {
        if !self.0.is_set().unwrap_or(true) {
            return None;
        }
        let mut code = Ended::Failed as u32;
        unsafe { GetExitCodeProcess(self.0.raw(), &mut code) };
        Some(Ended::from_code(code))
    }
}

/// `launcher` is `gputw-mcp.exe`.
pub fn start(launcher: &Path) -> io::Result<Running> {
    launch::detached(launcher, "--web").map(|started| Running(started.process))
}

/// Held by the one process of a group. It is there before the status is published.
pub(super) fn mutex_name(suffix: &str) -> Vec<u16> {
    wide(&format!("Local\\GPUtwMcp.Web{suffix}"))
}

pub fn is_running() -> io::Result<bool> {
    let name = mutex_name(&instance::suffix()?);
    let mutex = unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, name.as_ptr()) };
    Ok(Handle::new(mutex).is_ok())
}

/// Returns whether web access is over.
pub fn stop() -> io::Result<bool> {
    let stop = stop_event(&instance::suffix()?)?;
    let deadline = Instant::now() + STOP_LIMIT;
    while is_running()? {
        // Again each time: a process that is just starting clears old requests first.
        stop.signal();
        if Instant::now() >= deadline {
            return Ok(false);
        }
        thread::sleep(Duration::from_millis(50));
    }
    Ok(true)
}

/// Makes a running process use the new secret.
pub fn announce_new_secret() -> io::Result<()> {
    renew_event(&instance::suffix()?)?.signal();
    Ok(())
}
