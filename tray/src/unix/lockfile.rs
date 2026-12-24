//! Files that count only while the process that made them lives. That process keeps a lock on
//! the file, which the system releases however the process ends.

use crate::data::{create_private, DataDir};
use crate::instance;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Read, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

/// In the data folder.
pub const FOLDER: &str = "run";
const MAX_FILE: u64 = 65_536;
const RETRY: Duration = Duration::from_millis(20);

/// Where a group keeps these files. `suffix` is the one of `instance::suffix`.
pub fn folder(suffix: &str) -> io::Result<PathBuf> {
    let group = instance::validate(suffix.trim_start_matches('.'))?;
    #[cfg(test)]
    let data = DataDir::for_instance(&std::env::temp_dir(), group.as_deref());
    #[cfg(not(test))]
    let data = DataDir::for_instance(&DataDir::base()?, group.as_deref());
    let folder = data.root().join(FOLDER);
    create_private(&folder)?;
    Ok(folder)
}

fn same_file(file: &File, path: &Path) -> bool {
    match (file.metadata(), fs::symlink_metadata(path)) {
        (Ok(open), Ok(named)) => (open.dev(), open.ino()) == (named.dev(), named.ino()),
        _ => false,
    }
}

/// A file with a message of this process, removed when dropped.
pub struct Owned {
    path: PathBuf,
    file: File,
}

impl Owned {
    /// Replaces whatever has this path. Readers see all of `content` or nothing. Only one
    /// thread of one process may create a file with this path at a time.
    pub fn create(path: &Path, content: &str) -> io::Result<Self> {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let temporary = path.with_file_name(format!(".{name}.tmp"));
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&temporary)?;
        file.lock()?;
        file.write_all(content.as_bytes())?;
        fs::rename(&temporary, path)?;
        Ok(Self {
            path: path.to_owned(),
            file,
        })
    }
}

impl Drop for Owned {
    fn drop(&mut self) {
        if same_file(&self.file, &self.path) {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// The message at `path`, if the process that wrote it still lives.
pub fn read(path: &Path) -> Option<String> {
    // The owner can replace the file between opening it and looking at its lock.
    for _ in 0..100 {
        let mut file = File::open(path).ok()?;
        match file.try_lock_shared() {
            Err(TryLockError::WouldBlock) => {
                let mut text = String::new();
                (&mut file).take(MAX_FILE).read_to_string(&mut text).ok()?;
                return Some(text);
            }
            Ok(()) if same_file(&file, path) => return None,
            Ok(()) => {}
            Err(TryLockError::Error(_)) => return None,
        }
    }
    None
}

/// Removes the files of ended processes from `folder`. The caller makes sure that nobody
/// creates one meanwhile.
pub fn sweep(folder: &Path) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if File::open(&path).is_ok_and(|file| file.try_lock_shared().is_ok()) {
            let _ = fs::remove_file(path);
        }
    }
}

/// A lock that one process can hold. Its file stays.
pub struct Lock {
    _file: File,
}

impl Lock {
    /// `ErrorKind::TimedOut` when another process keeps it longer than `limit`.
    pub fn acquire(path: &Path, limit: Duration) -> io::Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        let deadline = Instant::now() + limit;
        loop {
            match file.try_lock() {
                Ok(()) => return Ok(Self { _file: file }),
                Err(TryLockError::Error(error)) => return Err(error),
                Err(TryLockError::WouldBlock) if Instant::now() >= deadline => {
                    return Err(io::ErrorKind::TimedOut.into())
                }
                Err(TryLockError::WouldBlock) => thread::sleep(RETRY),
            }
        }
    }
}

pub fn is_locked(path: &Path) -> bool {
    File::open(path)
        .is_ok_and(|file| matches!(file.try_lock_shared(), Err(TryLockError::WouldBlock)))
}

/// A request to another process: set while the file exists. It also counts as set once its
/// folder has been deleted or replaced, because nobody could reach the process any more.
pub struct Flag {
    path: PathBuf,
    /// Open, so that its number is not used again.
    folder: File,
}

impl Flag {
    pub fn at(path: PathBuf) -> io::Result<Self> {
        let folder = File::open(path.parent().unwrap_or(Path::new("/")))?;
        Ok(Self { path, folder })
    }

    pub fn is_set(&self) -> io::Result<bool> {
        let folder = self.path.parent().unwrap_or(Path::new("/"));
        Ok(self.path.try_exists()? || !same_file(&self.folder, folder))
    }

    pub fn signal(&self) -> io::Result<()> {
        File::create(&self.path).map(drop)
    }

    pub fn reset(&self) {
        let _ = fs::remove_file(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::TestDir;

    fn test_folder() -> TestDir {
        let test = TestDir::create();
        fs::create_dir_all(test.dir.root()).unwrap();
        test
    }

    #[test]
    fn a_message_lasts_as_long_as_its_owner() {
        let test = test_folder();
        let path = test.dir.root().join("status");
        assert_eq!(read(&path), None);
        let first = Owned::create(&path, "one").unwrap();
        assert_eq!(read(&path).as_deref(), Some("one"));
        let second = Owned::create(&path, "two").unwrap();
        drop(first);
        assert_eq!(read(&path).as_deref(), Some("two"));
        drop(second);
        assert_eq!(read(&path), None);
        assert_eq!(fs::read_dir(test.dir.root()).unwrap().count(), 0);
    }

    #[test]
    fn what_a_crash_leaves_is_ignored_and_swept() {
        let test = test_folder();
        let left = test.dir.root().join("1234");
        fs::write(&left, "codex\n\nflag").unwrap();
        assert_eq!(read(&left), None);
        let live = Owned::create(&test.dir.root().join("5678"), "claude").unwrap();
        sweep(test.dir.root());
        assert!(!left.exists());
        assert_eq!(
            read(&test.dir.root().join("5678")).as_deref(),
            Some("claude")
        );
        drop(live);
    }

    #[test]
    fn only_one_holds_a_lock() {
        let test = test_folder();
        let path = test.dir.root().join("lock");
        assert!(!is_locked(&path));
        let lock = Lock::acquire(&path, Duration::ZERO).unwrap();
        assert!(is_locked(&path));
        let error = Lock::acquire(&path, Duration::from_millis(50))
            .err()
            .unwrap();
        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
        drop(lock);
        assert!(!is_locked(&path));
        assert!(Lock::acquire(&path, Duration::ZERO).is_ok());
    }

    #[test]
    fn a_request_stays_until_it_is_taken() {
        let test = test_folder();
        let flag = Flag::at(test.dir.root().join("stop")).unwrap();
        assert!(!flag.is_set().unwrap());
        flag.signal().unwrap();
        flag.signal().unwrap();
        assert!(flag.is_set().unwrap());
        flag.reset();
        flag.reset();
        assert!(!flag.is_set().unwrap());
        // Someone deletes the data folder, and another command makes it again.
        fs::remove_dir_all(test.dir.root()).unwrap();
        assert!(flag.is_set().unwrap());
        assert!(flag.signal().is_err());
        fs::create_dir_all(test.dir.root()).unwrap();
        assert!(flag.is_set().unwrap());
    }
}
