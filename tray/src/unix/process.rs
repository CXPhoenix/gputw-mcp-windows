//! Child processes that end with this one, and one that does not.

use crate::keys::resolve;
use crate::package;
use std::io::{self, Read};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};

/// The option that turns this program into the guard of another process.
pub const GUARD: &str = "--guard";

/// Makes Linux end the child when the thread that starts it ends. That is either the main
/// thread or one that stops the child itself.
#[cfg(target_os = "linux")]
pub fn end_with_parent(command: &mut Command) -> &mut Command {
    let parent = std::process::id() as libc::pid_t;
    unsafe {
        command.pre_exec(move || {
            if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL as libc::c_ulong) != 0 {
                return Err(io::Error::last_os_error());
            }
            // This process may have ended before the request.
            if libc::getppid() != parent {
                return Err(io::Error::from_raw_os_error(libc::ESRCH));
            }
            Ok(())
        })
    }
}

/// Starts a process that ends `child` when this one is gone. For macOS, where the system does
/// not offer that. It notices because its standard input ends.
pub fn start_guard(child: &Child) -> io::Result<Child> {
    Command::new(package::this_program()?)
        .arg(GUARD)
        .arg(child.id().to_string())
        .env_remove(resolve::VARIABLE)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        // Whatever ends the group of this process must not end the guard first.
        .process_group(0)
        .spawn()
}

/// The guard itself.
pub fn guard(process: &str) -> io::Result<()> {
    let process: libc::pid_t = process
        .parse()
        .ok()
        .filter(|&process| process > 1)
        .ok_or(io::ErrorKind::InvalidInput)?;
    io::copy(&mut io::stdin().lock().by_ref(), &mut io::sink())?;
    unsafe { libc::kill(process, libc::SIGKILL) };
    Ok(())
}

/// Starts `gputw-mcp` with one of its own options in a session of its own, so that it goes on
/// when the terminal or the MCP client ends.
pub fn detached(launcher: &Path, option: &str) -> io::Result<Child> {
    let mut command = Command::new(launcher);
    command
        .arg(option)
        // It would otherwise sit in another long-lived process.
        .env_remove(resolve::VARIABLE)
        .current_dir("/")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() == -1 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
    command.spawn()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn a_child_ends_with_the_thread_that_started_it() {
        let mut child = std::thread::spawn(|| {
            let mut command = Command::new("sleep");
            end_with_parent(command.arg("60")).spawn().unwrap()
        })
        .join()
        .unwrap();
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(child.wait().unwrap().signal(), Some(libc::SIGKILL));
    }

    #[test]
    fn a_guard_needs_a_real_process() {
        for process in ["", "0", "1", "-5", "x"] {
            assert!(guard(process).is_err(), "{process}");
        }
    }
}
