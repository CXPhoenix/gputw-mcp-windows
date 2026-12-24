//! Small files in the run folder: requests that exist while they are open, and a lock.

use super::Ended;
use crate::unix::lockfile::{self, Flag, Lock};
use crate::unix::process;
use std::io;
use std::path::Path;
use std::process::Child;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

/// Someone who only looks holds the lock for a moment as well.
const LOCK_WAIT: Duration = Duration::from_millis(300);

pub(crate) type Request = Flag;
pub(crate) type Single = Lock;

/// Tells the process to end.
pub(crate) fn stop_request(suffix: &str) -> io::Result<Request> {
    Flag::at(lockfile::folder(suffix)?.join("web-stop"))
}

/// Tells the process that the secret part of the URL has changed.
pub(crate) fn renew_request(suffix: &str) -> io::Result<Request> {
    Flag::at(lockfile::folder(suffix)?.join("web-renew"))
}

/// A web access process that this process started.
pub struct Running(Mutex<Child>);

impl Running {
    /// Why it ended, or `None` while it runs.
    pub fn ended(&self) -> Option<Ended> {
        let mut child = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        match child.try_wait() {
            Ok(None) => None,
            // No code when a signal ended it.
            Ok(Some(status)) => Some(
                status
                    .code()
                    .map_or(Ended::Failed, |code| Ended::from_code(code as u32)),
            ),
            Err(_) => Some(Ended::Failed),
        }
    }
}

/// `launcher` is `gputw-mcp`.
pub fn start(launcher: &Path) -> io::Result<Running> {
    process::detached(launcher, "--web").map(|child| Running(Mutex::new(child)))
}

const LOCK: &str = "web.lock";

pub(super) fn is_running(suffix: &str) -> io::Result<bool> {
    Ok(lockfile::is_locked(&lockfile::folder(suffix)?.join(LOCK)))
}

pub(super) fn send(request: &Request) -> io::Result<()> {
    request.signal()
}

/// Held by the one process of a group, from before it publishes its status. `None` when web
/// access already runs.
pub(crate) fn single(suffix: &str) -> io::Result<Option<Single>> {
    match Lock::acquire(&lockfile::folder(suffix)?.join(LOCK), LOCK_WAIT) {
        Ok(lock) => Ok(Some(lock)),
        Err(error) if error.kind() == io::ErrorKind::TimedOut => Ok(None),
        Err(error) => Err(error),
    }
}
