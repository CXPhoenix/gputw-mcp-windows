//! Hidden key entry on an interactive console.

#[cfg(windows)]
#[path = "console/windows.rs"]
mod system;
#[cfg(unix)]
#[path = "console/unix.rs"]
mod system;

pub use system::{read_hidden, stdin_is_console};
