#![cfg_attr(windows, windows_subsystem = "windows")]

use gputw_mcp::keys::name::KeyName;
use gputw_mcp::package::PRODUCT;
use gputw_mcp::text::t;
use gputw_mcp::{args, session, updates, web};
#[cfg(unix)]
use gputw_mcp::{cli, unix::process};
#[cfg(windows)]
use gputw_mcp::{gui, gui::manager::Purpose, win};
use std::env;
use std::ffi::OsString;
#[cfg(unix)]
use std::path::Path;
use std::process::ExitCode;
#[cfg(windows)]
use std::ptr::null_mut;
#[cfg(windows)]
use windows_sys::Win32::UI::WindowsAndMessaging::MB_ICONINFORMATION;

fn main() -> ExitCode {
    #[cfg(windows)]
    if let Err(error) = win::harden_dll_search() {
        eprintln!("GPUtw MCP: {error}");
        return ExitCode::FAILURE;
    }
    let arguments: Vec<OsString> = env::args_os().skip(1).collect();
    #[cfg(unix)]
    if is_cli(&arguments) {
        return ExitCode::from(cli::main(arguments));
    }
    if args::contains_secret(&arguments) {
        eprintln!("GPUtw MCP: {}", t().secret_argument);
        return ExitCode::from(2);
    }
    match arguments.first().and_then(|argument| argument.to_str()) {
        Some("--stdio") => stdio(&arguments[1..]),
        Some("--version") => {
            // The packaging scripts look for this mark.
            let mark = if cfg!(feature = "update-test") {
                " (update test)"
            } else {
                ""
            };
            println!("{PRODUCT} {}{mark}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Some("--check-updates") => match updates::check() {
            Ok(report) => {
                println!("{}", report.to_json());
                if report.is_complete() {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::FAILURE
                }
            }
            Err(error) => {
                eprintln!("GPUtw MCP: {error}");
                ExitCode::FAILURE
            }
        },
        #[cfg(windows)]
        Some("key" | "skill") => {
            win::message_box(null_mut(), "GPUtw MCP", t().use_cli, MB_ICONINFORMATION);
            ExitCode::from(2)
        }
        #[cfg(windows)]
        None | Some("--keys") => ExitCode::from(gui::manager::run(Purpose::Open)),
        #[cfg(windows)]
        Some("--web-access") => ExitCode::from(gui::manager::run(Purpose::Web)),
        Some("--web") if arguments.len() == 1 => ExitCode::from(web::host::run()),
        #[cfg(windows)]
        Some("--update") if is_group(&arguments[1..]) => {
            ExitCode::from(gui::manager::run(Purpose::Update))
        }
        #[cfg(windows)]
        Some("--updated") if is_group(&arguments[1..]) => {
            ExitCode::from(gui::manager::run(Purpose::Updated))
        }
        #[cfg(unix)]
        Some(process::GUARD) if arguments.len() == 2 => {
            match process::guard(&arguments[1].to_string_lossy()) {
                Ok(()) => ExitCode::SUCCESS,
                Err(_) => ExitCode::FAILURE,
            }
        }
        _ => {
            eprintln!("{}", t().gui_usage);
            ExitCode::FAILURE
        }
    }
}

/// Elsewhere than on Windows one program does both jobs. `gputw-mcp-cli` is a link to it, and
/// its commands also work without the link.
#[cfg(unix)]
fn is_cli(arguments: &[OsString]) -> bool {
    let named_cli = env::args_os()
        .next()
        .is_some_and(|name| Path::new(&name).file_name() == Some("gputw-mcp-cli".as_ref()));
    let is_command = arguments
        .first()
        .is_some_and(|first| first == "--json" || !first.to_string_lossy().starts_with('-'));
    named_cli || is_command
}

/// Whether nothing follows. Explorer does not pass on `GPUTW_MCP_INSTANCE`, so in builds for
/// update tests a test group can follow as `--instance <name>`.
#[cfg(windows)]
fn is_group(rest: &[OsString]) -> bool {
    match rest {
        [] => true,
        [flag, name] if cfg!(feature = "update-test") && flag == "--instance" => {
            env::set_var(gputw_mcp::instance::VARIABLE, name);
            true
        }
        _ => false,
    }
}

fn stdio(rest: &[OsString]) -> ExitCode {
    let key = match rest {
        [] => None,
        [flag, name] if flag == "--key" => match name.to_str().and_then(KeyName::parse) {
            Some(name) => Some(name),
            None => {
                eprintln!("GPUtw MCP: {}", t().invalid_key_name);
                return ExitCode::from(2);
            }
        },
        _ => {
            eprintln!("{}", t().gui_usage);
            return ExitCode::from(2);
        }
    };
    match session::run(key) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("GPUtw MCP: {error}");
            ExitCode::FAILURE
        }
    }
}
