//! Starts, stops and informs the web access process. For the manager and the CLI.

use super::Ended;
use crate::instance;
use std::io;
use std::thread;
use std::time::{Duration, Instant};

#[cfg(windows)]
#[path = "control/windows.rs"]
mod system;
#[cfg(unix)]
#[path = "control/unix.rs"]
mod system;

pub(super) use system::{renew_request, single, stop_request, Request};
pub use system::{start, Running};

/// Long enough for the MCP server to be ended.
const STOP_LIMIT: Duration = Duration::from_secs(10);

pub fn is_running() -> io::Result<bool> {
    system::is_running(&instance::suffix()?)
}

/// Returns whether web access is over.
pub fn stop() -> io::Result<bool> {
    let stop = stop_request(&instance::suffix()?)?;
    let deadline = Instant::now() + STOP_LIMIT;
    while is_running()? {
        // Again each time: a process that is just starting clears old requests first.
        let _ = system::send(&stop);
        if Instant::now() >= deadline {
            return Ok(false);
        }
        thread::sleep(Duration::from_millis(50));
    }
    Ok(true)
}

/// Makes a running process use the new secret. An error means that one goes on with the old
/// secret.
pub fn announce_new_secret() -> io::Result<()> {
    let suffix = instance::suffix()?;
    match renew_request(&suffix).and_then(|renew| system::send(&renew)) {
        Err(_) if !system::is_running(&suffix)? => Ok(()),
        result => result,
    }
}
