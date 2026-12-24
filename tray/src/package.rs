//! What this package is called on this system, and where its own files are.

use std::env;
use std::io;
use std::path::{Path, PathBuf};

pub const fn by_system(
    windows: &'static str,
    macos: &'static str,
    linux: &'static str,
) -> &'static str {
    if cfg!(windows) {
        windows
    } else if cfg!(target_os = "macos") {
        macos
    } else {
        linux
    }
}

pub const PRODUCT: &str = by_system(
    "GPUtw MCP for Windows",
    "GPUtw MCP for macOS",
    "GPUtw MCP for Linux",
);

/// For the servers this program talks to.
pub const USER_AGENT: &str = by_system(
    concat!("GPUtw-MCP-Windows/", env!("CARGO_PKG_VERSION")),
    concat!("GPUtw-MCP-macOS/", env!("CARGO_PKG_VERSION")),
    concat!("GPUtw-MCP-Linux/", env!("CARGO_PKG_VERSION")),
);

/// The name of this client in an MCP handshake.
pub const CLIENT: &str = by_system("gputw-mcp-windows", "gputw-mcp-macos", "gputw-mcp-linux");

/// The name of this system in package names and pins.
pub const PLATFORM: &str = if cfg!(target_arch = "aarch64") {
    // Windows has one package, which also runs on ARM.
    by_system("windows-x64", "macos-arm64", "linux-arm64")
} else {
    by_system("windows-x64", "macos-x64", "linux-x64")
};

/// The file name of a program.
pub fn program(name: &str) -> String {
    format!("{name}{}", env::consts::EXE_SUFFIX)
}

/// This program. Elsewhere than on Windows it is often started through a link, and its
/// package is where the link leads.
pub fn this_program() -> io::Result<PathBuf> {
    let program = env::current_exe()?;
    if cfg!(windows) {
        Ok(program)
    } else {
        program.canonicalize()
    }
}

/// `name` in the folder of this program.
pub fn beside_program(name: impl AsRef<Path>) -> io::Result<PathBuf> {
    Ok(this_program()?.with_file_name(name.as_ref()))
}
