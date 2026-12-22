//! Hands a verified installer over to Windows and remembers how the update went.
//!
//! AI tools can be packaged (MSIX) apps. What they start may write to the registry where
//! nobody else sees it, and may not leave the tool's job. So the updater always starts
//! through Explorer, with a shortcut that only installed copies have.

use super::download::Verified;
use crate::connections::{process_liveness, Liveness};
use crate::instance;
use crate::launch::{self, Started};
use crate::updates::Version;
use crate::win::wide;
use serde_json::{json, Value};
use std::env;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use windows_sys::Win32::System::JobObjects::IsProcessInJob;
use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
use windows_sys::Win32::System::SystemInformation::{GetSystemDirectoryW, GetWindowsDirectoryW};
use windows_sys::Win32::System::Threading::{
    ResumeThread, TerminateProcess, WaitForSingleObject, CREATE_BREAKAWAY_FROM_JOB,
    CREATE_SUSPENDED,
};

/// Must match `AppId` in installer/gputw-mcp.iss.
const APP_ID: &str = "{8F0B5C1E-6D0B-4C0E-9A53-2B7C4D1E7A46}";
/// Runs `gputw-mcp.exe --update`. Made by the installer, next to the program.
const SHORTCUT: &str = "update.lnk";
const STATE: &str = "update-state.json";
const LOG: &str = "install.log";

/// Whether this copy can update itself: it was installed by the installer, and the build
/// has keys to check an update with.
pub fn is_supported() -> bool {
    !super::keys().is_empty() && shortcut().is_some_and(|path| path.is_file()) && is_installed()
}

fn shortcut() -> Option<PathBuf> {
    Some(env::current_exe().ok()?.with_file_name(SHORTCUT))
}

fn is_installed() -> bool {
    let same = || {
        let location = fs::canonicalize(install_location()?).ok()?;
        let program = fs::canonicalize(env::current_exe().ok()?.parent()?).ok()?;
        Some(location == program)
    };
    same().unwrap_or(false)
}

fn install_location() -> Option<OsString> {
    let suffix = instance::suffix().ok()?;
    let key = format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{APP_ID}{suffix}_is1");
    let mut text = vec![0u16; 32_768];
    let mut size = (text.len() * 2) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(&key).as_ptr(),
            wide("InstallLocation").as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            text.as_mut_ptr().cast(),
            &mut size,
        )
    };
    let end = text.iter().position(|&unit| unit == 0)?;
    (status == 0 && end > 0).then(|| OsString::from_wide(&text[..end]))
}

/// Opens the manager window with the update dialog, started by Explorer.
pub fn open_updater() -> io::Result<()> {
    let shortcut = shortcut().ok_or(io::ErrorKind::NotFound)?;
    let explorer = system_folder(GetWindowsDirectoryW)?.join("explorer.exe");
    launch::create(&explorer, &format!("\"{}\"", shortcut.display()), None, 0).map(drop)
}

fn system_folder(query: unsafe extern "system" fn(*mut u16, u32) -> u32) -> io::Result<PathBuf> {
    let mut text = [0u16; 260];
    let length = unsafe { query(text.as_mut_ptr(), text.len() as u32) } as usize;
    if length == 0 || length >= text.len() {
        return Err(io::Error::last_os_error());
    }
    Ok(OsString::from_wide(&text[..length]).into())
}

pub fn log_file(folder: &Path) -> PathBuf {
    folder.join(LOG)
}

/// Starts the installer. The caller must then exit, because the installer replaces its file.
/// If it cannot start, the installer is deleted.
pub fn start(installer: Verified, release: Version, folder: &Path) -> io::Result<()> {
    let result = start_outside_job(&installer, release, folder);
    if result.is_err() {
        let _ = fs::remove_file(folder.join(STATE));
        installer.discard();
    }
    result
}

fn start_outside_job(installer: &Verified, release: Version, folder: &Path) -> io::Result<()> {
    // Without /SUPPRESSMSGBOXES the installer still asks before it stops live connections,
    // and shows its errors.
    let arguments = format!(
        "/SILENT /NORESTART /INAPPUPDATE=1 /LOG=\"{}\"",
        log_file(folder).display()
    );
    let system = system_folder(GetSystemDirectoryW)?;
    let started = launch::create(
        installer.path(),
        &arguments,
        Some(&system),
        CREATE_SUSPENDED | CREATE_BREAKAWAY_FROM_JOB,
    )?;
    let ready = leaves_every_job(&started).and_then(|()| {
        let Liveness::Alive(created) = process_liveness(started.id) else {
            return Err(io::Error::other("the installer ended at once"));
        };
        State {
            version: release,
            pid: started.id,
            created,
        }
        .save(folder)
    });
    let resumed = ready.and_then(|()| {
        if unsafe { ResumeThread(started.thread.raw()) } == u32::MAX {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    });
    if resumed.is_err() {
        // Wait, because Windows cannot delete the file of a process that is still ending.
        unsafe {
            TerminateProcess(started.process.raw(), 1);
            WaitForSingleObject(started.process.raw(), 5_000);
        }
    }
    resumed
}

/// Breaking away can succeed and still leave a process in an outer job. If that job ends
/// with the AI tool, the installer would stop halfway.
fn leaves_every_job(started: &Started) -> io::Result<()> {
    let mut inside = 0;
    if unsafe { IsProcessInJob(started.process.raw(), null_mut(), &mut inside) } == 0 {
        return Err(io::Error::last_os_error());
    }
    if inside != 0 {
        return Err(io::Error::other(
            "the installer would close together with the program that started this one",
        ));
    }
    Ok(())
}

/// The installer this launcher last started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct State {
    version: Version,
    pid: u32,
    created: u64,
}

impl State {
    fn load(folder: &Path) -> Option<Self> {
        let json: Value = serde_json::from_slice(&fs::read(folder.join(STATE)).ok()?).ok()?;
        Some(Self {
            version: Version::parse(json["version"].as_str()?)?,
            pid: json["pid"].as_u64()?.try_into().ok()?,
            created: json["created"].as_u64()?,
        })
    }

    fn save(&self, folder: &Path) -> io::Result<()> {
        let json = json!({
            "schemaVersion": 1,
            "version": self.version.to_string(),
            "pid": self.pid,
            "created": self.created,
        });
        fs::write(folder.join(STATE), json.to_string())
    }
}

/// What the last update means for a manager window that is opening.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// No update was started, or it is installed.
    Nothing,
    /// The installer is still running and needs this program's file.
    Running,
    /// The installer ended, but this is still an older version.
    Incomplete(Version),
}

/// Reads and settles the last update. An unfinished one is reported once.
pub fn last_outcome(folder: &Path, current: Version) -> Outcome {
    let Some(state) = State::load(folder) else {
        return Outcome::Nothing;
    };
    if process_liveness(state.pid) == Liveness::Alive(state.created) {
        return Outcome::Running;
    }
    settle(folder);
    if state.version > current {
        Outcome::Incomplete(state.version)
    } else {
        Outcome::Nothing
    }
}

/// Forgets the last update.
pub fn settle(folder: &Path) {
    let _ = fs::remove_file(folder.join(STATE));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::TestDir;

    fn version(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    fn save(folder: &Path, pid: u32, created: u64) {
        fs::create_dir_all(folder).unwrap();
        State {
            version: version("0.7.0"),
            pid,
            created,
        }
        .save(folder)
        .unwrap();
    }

    #[test]
    fn an_update_is_running_only_while_its_installer_lives() {
        let test = TestDir::create();
        let folder = test.dir.root();
        let (old, new) = (version("0.6.0"), version("0.7.0"));
        assert_eq!(last_outcome(folder, old), Outcome::Nothing);

        let pid = std::process::id();
        let Liveness::Alive(created) = process_liveness(pid) else {
            panic!("this process is alive");
        };
        save(folder, pid, created);
        assert_eq!(last_outcome(folder, old), Outcome::Running);
        assert_eq!(last_outcome(folder, old), Outcome::Running);

        // The PID was reused, so the installer has ended. The failure is reported once.
        save(folder, pid, created + 1);
        assert_eq!(last_outcome(folder, old), Outcome::Incomplete(new));
        assert_eq!(last_outcome(folder, old), Outcome::Nothing);

        for current in ["0.7.0", "0.8.0"] {
            save(folder, pid, created + 1);
            assert_eq!(last_outcome(folder, version(current)), Outcome::Nothing);
            assert!(!folder.join(STATE).exists());
        }
        fs::write(folder.join(STATE), "damaged").unwrap();
        assert_eq!(last_outcome(folder, old), Outcome::Nothing);
    }

    #[test]
    fn copies_without_an_installer_cannot_update_themselves() {
        assert!(!is_installed());
        assert!(!is_supported());
    }

    #[test]
    fn windows_folders_are_found() {
        assert!(system_folder(GetWindowsDirectoryW)
            .unwrap()
            .join("explorer.exe")
            .is_file());
        assert!(system_folder(GetSystemDirectoryW).unwrap().is_dir());
    }
}
