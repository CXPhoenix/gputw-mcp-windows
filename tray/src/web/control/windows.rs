//! Named events and a named mutex.

use super::Ended;
use crate::launch;
use crate::win::{event, shared, wide, Handle};
use std::io;
use std::path::Path;
use std::ptr::null;
use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows_sys::Win32::System::Threading::{
    CreateMutexW, GetExitCodeProcess, OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE,
};

pub(crate) type Request = Handle;
pub(crate) type Single = Handle;

/// Tells the process to end.
pub(crate) fn stop_request(suffix: &str) -> io::Result<Handle> {
    shared(event(Some(&wide(&format!(
        "Local\\GPUtwMcp.WebStop{suffix}"
    ))))?)
}

/// Tells the process that the secret part of the URL has changed.
pub(crate) fn renew_request(suffix: &str) -> io::Result<Handle> {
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

fn mutex_name(suffix: &str) -> Vec<u16> {
    wide(&format!("Local\\GPUtwMcp.Web{suffix}"))
}

pub(super) fn is_running(suffix: &str) -> io::Result<bool> {
    let name = mutex_name(suffix);
    let mutex = unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, name.as_ptr()) };
    Ok(Handle::new(mutex).is_ok())
}

pub(super) fn send(request: &Request) -> io::Result<()> {
    request.signal();
    Ok(())
}

/// Held by the one process of a group, from before it publishes its status. `None` when web
/// access already runs.
pub(crate) fn single(suffix: &str) -> io::Result<Option<Single>> {
    let name = mutex_name(suffix);
    let raw = unsafe { CreateMutexW(null(), 0, name.as_ptr()) };
    let existed = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    let handle = shared(Handle::new(raw)?)?;
    Ok((!existed).then_some(handle))
}
