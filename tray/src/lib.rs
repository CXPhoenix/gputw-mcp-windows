//! Shared code for `gputw-mcp` and `gputw-mcp-cli`.

// The public Win32 helpers take `HWND` and `PCWSTR` values. They are opaque handles and
// string pointers that are only passed on to Win32, never dereferenced in Rust, so marking
// every helper `unsafe` would add noise without adding safety.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
compile_error!("GPUtw MCP supports Windows, Linux and macOS");
#[cfg(all(not(windows), feature = "update-test"))]
compile_error!("in-app updates exist only on Windows");

pub mod args;
pub mod cli;
pub mod clock;
pub mod connections;
pub mod console;
pub mod data;
#[cfg(windows)]
pub mod gui;
pub mod http;
pub mod instance;
pub mod keys;
pub mod lang;
#[cfg(windows)]
pub mod launch;
pub mod mcp_config;
pub mod notice;
pub mod package;
pub mod platform;
pub mod random;
pub mod session;
pub mod sha256;
#[cfg(windows)]
pub mod shared_memory;
pub mod skill;
pub mod text;
#[cfg(windows)]
pub mod tray;
#[cfg(unix)]
pub mod unix;
#[cfg(windows)]
pub mod update;
pub mod updates;
pub mod verified;
pub mod web;
#[cfg(windows)]
pub mod win;
