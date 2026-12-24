//! Opens the manager window, the updater or a fixed web page.

use crate::keys::resolve;
use crate::lang;
use crate::notice::NoticeAction;
use crate::platform::present::status_url;
use crate::update::install;
use crate::updates::{DOWNLOAD_URL, RELEASE_URL};
use crate::win::{wide, Handle};
use std::env;
use std::ffi::OsString;
use std::io;
use std::mem::size_of;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::ERROR_ACCESS_DENIED;
use windows_sys::Win32::System::Threading::{
    CreateProcessW, CREATE_BREAKAWAY_FROM_JOB, CREATE_UNICODE_ENVIRONMENT, PROCESS_CREATION_FLAGS,
    PROCESS_INFORMATION, STARTUPINFOW,
};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, SW_SHOWNORMAL};

pub fn open_url(url: &str) {
    unsafe {
        ShellExecuteW(
            null_mut(),
            wide("open").as_ptr(),
            wide(url).as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
}

/// A `CreateProcessW` environment block: `NAME=value` entries sorted by name, each ending
/// in NUL, with a final NUL. `GPUTW_API_KEY` (from the MCP client) is left out: the manager
/// never needs it, and it would otherwise sit in another long-lived process and pass on to
/// anything the manager opens. `GPUTW_MCP_INSTANCE` and everything else are kept.
pub fn environment_block(variables: impl IntoIterator<Item = (OsString, OsString)>) -> Vec<u16> {
    let mut kept: Vec<(OsString, OsString)> = variables
        .into_iter()
        .filter(|(name, _)| !name.eq_ignore_ascii_case(resolve::VARIABLE))
        .collect();
    kept.sort_by_key(|(name, _)| name.to_ascii_uppercase());
    let mut block = Vec::new();
    for (name, value) in &kept {
        block.extend(name.encode_wide());
        block.push(u16::from(b'='));
        block.extend(value.encode_wide());
        block.push(0);
    }
    if kept.is_empty() {
        block.push(0);
    }
    block.push(0);
    block
}

/// A process started by `create`.
pub struct Started {
    pub process: Handle,
    pub thread: Handle,
    pub id: u32,
}

/// Starts a program without inheriting any handle, so it never receives this connection's
/// MCP pipes, and without the client's `GPUTW_API_KEY`. `arguments` must already be quoted.
pub fn create(
    program: &Path,
    arguments: &str,
    folder: Option<&Path>,
    flags: PROCESS_CREATION_FLAGS,
) -> io::Result<Started> {
    let units = |path: &Path| -> Vec<u16> { path.as_os_str().encode_wide().chain([0]).collect() };
    let application = units(program);
    let mut command_line: Vec<u16> = "\""
        .encode_utf16()
        .chain(program.as_os_str().encode_wide())
        .chain(format!("\" {arguments}").encode_utf16())
        .chain([0])
        .collect();
    let folder = folder.map(units);
    let startup = STARTUPINFOW {
        cb: size_of::<STARTUPINFOW>() as u32,
        ..Default::default()
    };
    let environment = environment_block(env::vars_os());
    let mut process = PROCESS_INFORMATION::default();
    let created = unsafe {
        CreateProcessW(
            application.as_ptr(),
            command_line.as_mut_ptr(),
            null(),
            null(),
            0,
            CREATE_UNICODE_ENVIRONMENT | flags,
            environment.as_ptr().cast(),
            folder.as_ref().map_or(null(), |folder| folder.as_ptr()),
            &startup,
            &mut process,
        )
    };
    if created == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(Started {
        process: Handle::new(process.hProcess)?,
        thread: Handle::new(process.hThread)?,
        id: process.dwProcessId,
    })
}

/// Starts `gputw-mcp.exe` with one of its own options, on its own.
pub fn detached(launcher: &Path, option: &str) -> io::Result<Started> {
    // Leave the MCP client's job if it allows that, so closing the client (which may kill
    // its job) does not end this one too.
    match create(launcher, option, None, CREATE_BREAKAWAY_FROM_JOB) {
        Err(error) if error.raw_os_error() == Some(ERROR_ACCESS_DENIED as i32) => {
            create(launcher, option, None, 0)
        }
        result => result,
    }
}

fn open_manager(option: &str) -> io::Result<()> {
    let started = detached(&env::current_exe()?, option)?;
    unsafe { AllowSetForegroundWindow(started.id) };
    Ok(())
}

pub fn act(action: NoticeAction) {
    match action {
        NoticeAction::Nothing => {}
        NoticeAction::Releases => open_url(RELEASE_URL),
        NoticeAction::Manager => {
            let _ = open_manager("--keys");
        }
        NoticeAction::Web => {
            let _ = open_manager("--web-access");
        }
        NoticeAction::Status => open_url(&status_url(lang::content_lang())),
        NoticeAction::Download => {
            if !install::is_supported() || install::open_updater().is_err() {
                open_url(DOWNLOAD_URL);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(name: &str, value: &str) -> (OsString, OsString) {
        (name.into(), value.into())
    }

    #[test]
    fn manager_environment_leaves_out_the_api_key() {
        let block = environment_block([
            pair("PATH", r"C:\Windows"),
            pair("gputw_api_key", "gputw_live_secret1111"),
            pair("GPUTW_MCP_INSTANCE", "test"),
        ]);
        let text = String::from_utf16(&block).unwrap();
        assert_eq!(text, "GPUTW_MCP_INSTANCE=test\0PATH=C:\\Windows\0\0");
        assert_eq!(environment_block([pair("GPUTW_API_KEY", "x")]), [0, 0]);
    }
}
