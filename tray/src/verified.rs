//! Programs the launcher downloads: stored only if they are the expected file, and checked
//! again before they run.
//!
//! An incomplete file is called `….part`, which Windows does not run. It becomes a program
//! only after its size and SHA-256 match, and is then checked once more through a handle that
//! keeps others from changing it.

use crate::data::{create_private, DataDir};
use crate::package;
use crate::sha256::Hasher;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(windows)]
use crate::{instance, update::Refusal, win::from_wide_ptr};
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
#[cfg(windows)]
use std::{os::windows::fs::OpenOptionsExt, ptr::null_mut};
#[cfg(windows)]
use windows_sys::Win32::{
    Storage::FileSystem::FILE_SHARE_READ,
    System::Com::CoTaskMemFree,
    UI::Shell::{FOLDERID_LocalAppData, SHGetKnownFolderPath},
};

pub(crate) const PARTIAL: &str = "part";

/// What a file has to be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expected {
    pub size: u64,
    /// Lowercase hexadecimal SHA-256.
    pub sha256: String,
}

/// Receives a file in pieces.
pub type Sink<'a> = dyn FnMut(&[u8]) -> io::Result<()> + 'a;

#[derive(Debug)]
pub enum Failure {
    Cancelled,
    /// The update information cannot be trusted or used.
    #[cfg(windows)]
    Refused(Refusal),
    /// The file could not be downloaded.
    Network(io::Error),
    /// The file is not the expected one.
    Mismatch,
    /// The file could not be stored.
    File(io::Error),
}

impl fmt::Display for Failure {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Failure::Cancelled => output.write_str("cancelled"),
            #[cfg(windows)]
            Failure::Refused(refusal) => refusal.fmt(output),
            Failure::Network(error) => write!(output, "could not download the file: {error}"),
            Failure::Mismatch => output.write_str("the file is not the expected one"),
            Failure::File(error) => write!(output, "could not store the file: {error}"),
        }
    }
}

impl std::error::Error for Failure {}

/// A program whose content is the expected one. On Windows, others can read and run the file,
/// but not change, rename or delete it, as long as this value lives.
#[derive(Debug)]
pub struct Verified {
    path: PathBuf,
    _lock: File,
}

impl Verified {
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Deletes a file that will not be used.
    pub fn discard(self) {
        let Self { path, _lock } = self;
        drop(_lock);
        let _ = fs::remove_file(path);
    }
}

/// Deletes a file unless the download succeeds.
struct Unfinished {
    path: PathBuf,
    keep: bool,
}

impl Drop for Unfinished {
    fn drop(&mut self) {
        if !self.keep {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// Hands a whole file to the sink in pieces, and stops when the sink fails.
pub type Reader<'a> = dyn FnMut(&mut Sink) -> io::Result<()> + 'a;

/// Stores what `read` delivers as the program `<name>` in `folder`, if it is the `expected` file.
pub fn store(
    read: &mut Reader,
    expected: &Expected,
    folder: &Path,
    name: &str,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64),
) -> Result<Verified, Failure> {
    create_private(folder).map_err(Failure::File)?;
    let partial = folder.join(format!("{name}.{PARTIAL}"));
    let complete = folder.join(package::program(name));

    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    // No sharing, so `clean` in another process cannot remove a running download.
    #[cfg(windows)]
    options.share_mode(0);
    let file = options.open(&partial).map_err(Failure::File)?;
    let mut unfinished = Unfinished {
        path: partial.clone(),
        keep: false,
    };
    // Takes the file, so it is closed before Windows has to rename or delete it.
    receive(read, expected, file, cancel, progress)?;
    #[cfg(unix)]
    fs::set_permissions(&partial, fs::Permissions::from_mode(0o500)).map_err(Failure::File)?;
    fs::rename(&partial, &complete).map_err(Failure::File)?;
    unfinished.keep = true;

    let mut unverified = Unfinished {
        path: complete.clone(),
        keep: false,
    };
    let verified = open_verified(&complete, expected)?;
    if cancel.load(Ordering::Relaxed) {
        // `verified` is dropped first, then `unverified` deletes the file.
        return Err(Failure::Cancelled);
    }
    unverified.keep = true;
    Ok(verified)
}

fn receive(
    read: &mut Reader,
    expected: &Expected,
    mut file: File,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64),
) -> Result<(), Failure> {
    let mut hasher = Hasher::default();
    let mut received = 0;
    // Why the sink stopped the transfer, which `read` only reports as an I/O error.
    let mut stopped = None;
    let result = read(&mut |piece| {
        let total = received + piece.len() as u64;
        let failure = if cancel.load(Ordering::Relaxed) {
            Failure::Cancelled
        } else if total > expected.size {
            Failure::Mismatch
        } else if let Err(error) = file.write_all(piece) {
            Failure::File(error)
        } else {
            hasher.update(piece);
            received = total;
            progress(received);
            return Ok(());
        };
        stopped = Some(failure);
        Err(io::ErrorKind::Interrupted.into())
    });
    if let Some(failure) = stopped {
        return Err(failure);
    }
    // Cancelling while the transfer stands still or right after its last piece also counts.
    if cancel.load(Ordering::Relaxed) {
        return Err(Failure::Cancelled);
    }
    result.map_err(Failure::Network)?;
    if received < expected.size {
        return Err(Failure::Network(io::ErrorKind::UnexpectedEof.into()));
    }
    if hasher.finish_hex() != expected.sha256 {
        return Err(Failure::Mismatch);
    }
    Ok(())
}

/// The file at `path`, if it is the `expected` one.
pub fn open_verified(path: &Path, expected: &Expected) -> Result<Verified, Failure> {
    let lock = lock_if_unchanged(path, expected)?;
    Ok(Verified {
        path: path.to_owned(),
        _lock: lock,
    })
}

/// Opens the file so that nobody can change it, and only then checks its content. Other
/// systems have no such lock; there the folder, which only the user can write to, has to do.
pub(crate) fn lock_if_unchanged(path: &Path, expected: &Expected) -> Result<File, Failure> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    options.share_mode(FILE_SHARE_READ);
    let mut file = options.open(path).map_err(Failure::File)?;
    if file.metadata().map_err(Failure::File)?.len() != expected.size {
        return Err(Failure::Mismatch);
    }
    let mut hasher = Hasher::default();
    let mut buffer = [0; 65_536];
    loop {
        match file.read(&mut buffer).map_err(Failure::File)? {
            0 => break,
            count => hasher.update(&buffer[..count]),
        }
    }
    if hasher.finish_hex() != expected.sha256 {
        return Err(Failure::Mismatch);
    }
    Ok(file)
}

/// The launcher's data folder, for programs it downloads and runs. The path comes from Windows,
/// not from `LOCALAPPDATA`, which the program that started the launcher can set to a folder
/// others can write to.
#[cfg(windows)]
pub fn data_folder() -> io::Result<PathBuf> {
    let mut text = null_mut();
    let status = unsafe { SHGetKnownFolderPath(&FOLDERID_LocalAppData, 0, null_mut(), &mut text) };
    let base = unsafe { from_wide_ptr(text) };
    unsafe { CoTaskMemFree(text.cast()) };
    if status < 0 {
        return Err(io::Error::from_raw_os_error(status));
    }
    let data = DataDir::for_instance(Path::new(&base), instance::current()?.as_deref());
    Ok(data.root().to_owned())
}

#[cfg(unix)]
pub fn data_folder() -> io::Result<PathBuf> {
    Ok(DataDir::user()?.root().to_owned())
}
