//! Fetches the update information and the installer of a release.
//!
//! An incomplete installer is called `….part`, which Windows does not run. It becomes an
//! `.exe` only after its size and SHA-256 match the signed update information, and is then
//! checked once more through a handle that keeps others from changing it.

use super::manifest::{Installer, INSTALLER_NAME};
use super::signature::PublicKey;
use super::{Refusal, MANIFEST_NAME, MAX_FILE, SIGNATURE_NAME};
use crate::data::DataDir;
use crate::http;
use crate::instance;
use crate::sha256::Hasher;
use crate::updates::Version;
use crate::win::from_wide_ptr;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};
use windows_sys::Win32::Security::Cryptography::{
    BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG,
};
use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::UI::Shell::{FOLDERID_LocalAppData, SHGetKnownFolderPath};

/// Files this module creates start with this, so that `clean` leaves everything else alone.
const PREFIX: &str = "GPUtw-MCP-update-";
const PARTIAL: &str = "part";
const COMPLETE: &str = "exe";

/// Receives a file in pieces.
pub type Sink<'a> = dyn FnMut(&[u8]) -> io::Result<()> + 'a;

/// Where the files of a release come from.
pub trait Source {
    /// Hands the content of `file` to `sink` in pieces, and stops when `sink` fails.
    fn read(&self, release: Version, file: &str, sink: &mut Sink) -> io::Result<()>;
}

/// The releases of this project.
pub struct GitHub;

impl Source for GitHub {
    fn read(&self, release: Version, file: &str, sink: &mut Sink) -> io::Result<()> {
        let path = format!("/CXPhoenix/gputw-mcp-windows/releases/download/v{release}/{file}");
        http::download("github.com", &path, sink)
    }
}

#[derive(Debug)]
pub enum Failure {
    Cancelled,
    /// The update information cannot be trusted or used.
    Refused(Refusal),
    /// The release could not be read.
    Network(io::Error),
    /// The installer is not the one that was signed.
    Mismatch,
    /// The installer could not be stored.
    File(io::Error),
}

impl fmt::Display for Failure {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Failure::Cancelled => output.write_str("cancelled"),
            Failure::Refused(refusal) => refusal.fmt(output),
            Failure::Network(error) => write!(output, "could not download the update: {error}"),
            Failure::Mismatch => output.write_str("the installer is not the signed one"),
            Failure::File(error) => write!(output, "could not store the update: {error}"),
        }
    }
}

impl std::error::Error for Failure {}

/// The signed description of the installer of `release`.
pub fn describe(
    source: &dyn Source,
    keys: &[PublicKey],
    release: Version,
    current: Version,
) -> Result<Installer, Failure> {
    let small = |file| {
        let mut content = Vec::new();
        let mut too_large = false;
        let result = source.read(release, file, &mut |piece| {
            too_large = content.len() + piece.len() > MAX_FILE;
            if too_large {
                return Err(io::ErrorKind::FileTooLarge.into());
            }
            content.extend_from_slice(piece);
            Ok(())
        });
        match result {
            _ if too_large => Err(Failure::Refused(Refusal::TooLarge)),
            Ok(()) => Ok(content),
            Err(error) => Err(Failure::Network(error)),
        }
    };
    let manifest = small(MANIFEST_NAME)?;
    let signature = small(SIGNATURE_NAME)?;
    super::verify(&manifest, &signature, keys, release, current).map_err(Failure::Refused)
}

/// An installer whose content matches the signed update information. Others can read and run
/// the file, but not change, rename or delete it, as long as this value lives.
#[derive(Debug)]
pub struct Verified {
    path: PathBuf,
    _lock: File,
}

impl Verified {
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Deletes an installer that will not be started.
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

/// Downloads and checks the installer. `progress` receives the number of bytes so far. After
/// a failure or cancellation, no file is left behind.
pub fn fetch(
    source: &dyn Source,
    release: Version,
    installer: &Installer,
    folder: &Path,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64),
) -> Result<Verified, Failure> {
    let name = format!(
        "{PREFIX}{release}-{:016x}",
        random().map_err(Failure::File)?
    );
    store(
        &mut |sink| source.read(release, INSTALLER_NAME, sink),
        installer,
        folder,
        &name,
        cancel,
        progress,
    )
}

/// Hands a whole file to the sink in pieces, and stops when the sink fails.
pub type Reader<'a> = dyn FnMut(&mut Sink) -> io::Result<()> + 'a;

/// Stores what `read` delivers as `<name>.exe` in `folder`, if it is the `expected` file.
pub fn store(
    read: &mut Reader,
    expected: &Installer,
    folder: &Path,
    name: &str,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64),
) -> Result<Verified, Failure> {
    fs::create_dir_all(folder).map_err(Failure::File)?;
    let partial = folder.join(format!("{name}.{PARTIAL}"));
    let complete = folder.join(format!("{name}.{COMPLETE}"));

    // No sharing, so `clean` in another process cannot remove a running download.
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .share_mode(0)
        .open(&partial)
        .map_err(Failure::File)?;
    let mut unfinished = Unfinished {
        path: partial.clone(),
        keep: false,
    };
    // Takes the file, so it is closed before Windows has to rename or delete it.
    receive(read, expected, file, cancel, progress)?;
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
    installer: &Installer,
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
        } else if total > installer.size {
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
    if received < installer.size {
        return Err(Failure::Network(io::ErrorKind::UnexpectedEof.into()));
    }
    if hasher.finish_hex() != installer.sha256 {
        return Err(Failure::Mismatch);
    }
    Ok(())
}

/// The file at `path`, if it is the `expected` one.
pub fn open_verified(path: &Path, expected: &Installer) -> Result<Verified, Failure> {
    let lock = lock_if_unchanged(path, expected)?;
    Ok(Verified {
        path: path.to_owned(),
        _lock: lock,
    })
}

/// Opens the file so that nobody can change it, and only then checks its content.
fn lock_if_unchanged(path: &Path, installer: &Installer) -> Result<File, Failure> {
    let mut file = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(path)
        .map_err(Failure::File)?;
    if file.metadata().map_err(Failure::File)?.len() != installer.size {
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
    if hasher.finish_hex() != installer.sha256 {
        return Err(Failure::Mismatch);
    }
    Ok(file)
}

/// Deletes installers of earlier updates. Files still in use stay until the next time.
pub fn clean(folder: &Path) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for path in entries.flatten().map(|entry| entry.path()) {
        let ours = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with(PREFIX));
        let kind = path.extension().and_then(|extension| extension.to_str());
        if ours && matches!(kind, Some(PARTIAL | COMPLETE)) {
            let _ = fs::remove_file(path);
        }
    }
}

/// Where updates are stored.
pub fn folder() -> io::Result<PathBuf> {
    Ok(data_folder()?.join("updates"))
}

/// The launcher's data folder, for programs it downloads and runs. The path comes from Windows, not from `LOCALAPPDATA`, which the
/// program that started the launcher can set to a folder others can write to.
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

fn random() -> io::Result<u64> {
    let mut bytes = [0; 8];
    let status = unsafe {
        BCryptGenRandom(
            null_mut(),
            bytes.as_mut_ptr(),
            bytes.len() as u32,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    if status != 0 {
        return Err(io::Error::other("Windows could not create a random name"));
    }
    Ok(u64::from_le_bytes(bytes))
}

#[cfg(test)]
mod tests {
    use super::super::manifest::testing::sample;
    use super::super::signature::testing::KeyPair;
    use super::*;
    use crate::data::TestDir;
    use crate::sha256::hex_digest;
    use std::cell::RefCell;
    use std::collections::HashMap;

    #[derive(Default)]
    struct Fake {
        files: HashMap<String, Vec<u8>>,
        /// The connection breaks after this many bytes.
        breaks_after: Option<usize>,
        requests: RefCell<Vec<String>>,
    }

    impl Source for Fake {
        fn read(&self, release: Version, file: &str, sink: &mut Sink) -> io::Result<()> {
            self.requests.borrow_mut().push(format!("{release}/{file}"));
            let content = self.files.get(file).ok_or(io::ErrorKind::NotFound)?;
            let end = self
                .breaks_after
                .map_or(content.len(), |end| end.min(content.len()));
            content[..end].chunks(1_000).try_for_each(sink)?;
            if end < content.len() {
                return Err(io::ErrorKind::ConnectionReset.into());
            }
            Ok(())
        }
    }

    fn version(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    fn installer(content: &[u8]) -> Installer {
        Installer {
            size: content.len() as u64,
            sha256: hex_digest(content),
        }
    }

    fn content() -> Vec<u8> {
        (0..10_500u32).map(|n| (n % 253) as u8).collect()
    }

    fn serving(content: &[u8]) -> Fake {
        Fake {
            files: HashMap::from([(INSTALLER_NAME.to_owned(), content.to_vec())]),
            ..Fake::default()
        }
    }

    fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    fn run(source: &Fake, installer: &Installer, folder: &Path) -> Result<Verified, Failure> {
        let cancel = AtomicBool::new(false);
        fetch(
            source,
            version("0.7.0"),
            installer,
            folder,
            &cancel,
            &mut |_| {},
        )
    }

    #[test]
    fn a_matching_installer_is_stored_and_locked() {
        let test = TestDir::create();
        let folder = test.dir.root();
        let content = content();
        let source = serving(&content);
        let mut seen = Vec::new();
        let verified = fetch(
            &source,
            version("0.7.0"),
            &installer(&content),
            folder,
            &AtomicBool::new(false),
            &mut |bytes| seen.push(bytes),
        )
        .unwrap();
        assert_eq!(source.requests.take(), [format!("0.7.0/{INSTALLER_NAME}")]);
        assert_eq!((seen[0], *seen.last().unwrap()), (1_000, 10_500));

        let path = verified.path().to_owned();
        assert_eq!(names(folder).len(), 1);
        assert_eq!(path.extension().unwrap(), COMPLETE);
        // Readable, but nobody can swap it.
        assert_eq!(fs::read(&path).unwrap(), content);
        assert!(fs::write(&path, b"other").is_err());
        assert!(fs::rename(&path, folder.join("other.exe")).is_err());
        clean(folder);
        assert!(path.exists());

        verified.discard();
        assert!(names(folder).is_empty());
    }

    #[test]
    fn a_locked_installer_can_be_started() {
        let test = TestDir::create();
        let system = std::env::var_os("SystemRoot").unwrap();
        let content = fs::read(Path::new(&system).join(r"System32\hostname.exe")).unwrap();
        let verified = run(&serving(&content), &installer(&content), test.dir.root()).unwrap();
        let output = std::process::Command::new(verified.path())
            .output()
            .unwrap();
        assert!(output.status.success());
        verified.discard();
    }

    #[test]
    fn nothing_is_left_after_a_failure() {
        let test = TestDir::create();
        let folder = test.dir.root();
        let content = content();
        let expected = installer(&content);

        let mut changed = content.clone();
        changed[5_000] ^= 1;
        let longer = [&content[..], b"!"].concat();
        for wrong in [changed, longer] {
            let result = run(&serving(&wrong), &expected, folder);
            assert!(matches!(result, Err(Failure::Mismatch)), "{result:?}");
            assert!(names(folder).is_empty());
        }

        let missing = run(&Fake::default(), &expected, folder);
        // Some servers close a broken transfer without an error.
        let short = run(&serving(&content[..9_999]), &expected, folder);
        let broken = Fake {
            breaks_after: Some(4_000),
            ..serving(&content)
        };
        for result in [missing, short, run(&broken, &expected, folder)] {
            assert!(matches!(result, Err(Failure::Network(_))), "{result:?}");
        }
        assert!(names(folder).is_empty());
    }

    #[test]
    fn cancelling_stops_the_transfer() {
        let test = TestDir::create();
        let folder = test.dir.root();
        let content = content();
        for stop_at in [3_000, 10_500] {
            let cancel = AtomicBool::new(false);
            let mut last = 0;
            let result = fetch(
                &serving(&content),
                version("0.7.0"),
                &installer(&content),
                folder,
                &cancel,
                &mut |bytes| {
                    last = bytes;
                    cancel.store(bytes >= stop_at, Ordering::Relaxed);
                },
            );
            assert!(matches!(result, Err(Failure::Cancelled)), "{result:?}");
            assert_eq!(last, stop_at);
            assert!(names(folder).is_empty());
        }
    }

    #[test]
    fn a_file_changed_on_disk_is_refused() {
        let test = TestDir::create();
        fs::create_dir_all(test.dir.root()).unwrap();
        let path = test.dir.root().join("setup.exe");
        let expected = installer(&content());
        let mut changed = content();
        changed[0] ^= 1;
        for wrong in [changed, vec![0; 3]] {
            fs::write(&path, wrong).unwrap();
            let result = lock_if_unchanged(&path, &expected);
            assert!(matches!(result, Err(Failure::Mismatch)), "{result:?}");
        }
    }

    #[test]
    fn cleaning_removes_only_update_files_that_are_not_in_use() {
        let test = TestDir::create();
        let folder = test.dir.root();
        clean(folder);
        fs::create_dir_all(folder).unwrap();
        for name in [
            "GPUtw-MCP-update-0.7.0-1.exe",
            "GPUtw-MCP-update-0.7.0-2.part",
            "GPUtw-MCP-update-notes.txt",
            "install.log",
            "other.exe",
        ] {
            fs::write(folder.join(name), b"x").unwrap();
        }
        let busy = OpenOptions::new()
            .write(true)
            .create_new(true)
            .share_mode(0)
            .open(folder.join("GPUtw-MCP-update-0.7.0-3.part"))
            .unwrap();
        clean(folder);
        assert_eq!(
            names(folder),
            [
                "GPUtw-MCP-update-0.7.0-3.part",
                "GPUtw-MCP-update-notes.txt",
                "install.log",
                "other.exe"
            ]
        );
        drop(busy);
        clean(folder);
        assert_eq!(names(folder).len(), 3);
    }

    #[test]
    fn update_information_must_be_small_and_signed() {
        let key = KeyPair::generate();
        let manifest = sample("0.7.0").to_string().into_bytes();
        let signature = key.sign(&manifest);
        let source = |manifest: &[u8], signature: &[u8]| Fake {
            files: HashMap::from([
                (MANIFEST_NAME.to_owned(), manifest.to_vec()),
                (SIGNATURE_NAME.to_owned(), signature.to_vec()),
            ]),
            ..Fake::default()
        };
        let check =
            |source: &Fake| describe(source, &[key.public()], version("0.7.0"), version("0.6.0"));
        assert_eq!(
            check(&source(&manifest, &signature)).unwrap().size,
            24_842_446
        );
        assert!(matches!(
            check(&source(b"{}", &signature)),
            Err(Failure::Refused(Refusal::Signature))
        ));
        let large = vec![b' '; MAX_FILE + 1];
        for source in [source(&large, &signature), source(&manifest, &large)] {
            assert!(matches!(
                check(&source),
                Err(Failure::Refused(Refusal::TooLarge))
            ));
        }
        assert!(matches!(check(&Fake::default()), Err(Failure::Network(_))));
    }

    #[test]
    fn updates_live_in_the_data_folder_of_this_account() {
        let folder = folder().unwrap();
        assert!(folder.is_absolute() && folder.ends_with("updates"));
    }

    /// Run with `cargo test -- --ignored downloads_a_published_installer`.
    #[test]
    #[ignore = "downloads about 25 MB from GitHub"]
    fn downloads_a_published_installer() {
        let test = TestDir::create();
        let release = version("0.5.1");
        let installer = Installer {
            size: 24_842_446,
            sha256: "d1d96458c774694920d8124d8be508db25e8bae985dfe08efad9980fdc6ce536".into(),
        };
        let cancel = AtomicBool::new(false);
        let mut last = 0;
        let verified = fetch(
            &GitHub,
            release,
            &installer,
            test.dir.root(),
            &cancel,
            &mut |bytes| last = bytes,
        )
        .unwrap();
        assert_eq!(last, installer.size);
        verified.discard();

        // That release has no update information.
        let missing = describe(&GitHub, &[[0; 64]], release, version("0.5.0"));
        assert!(matches!(missing, Err(Failure::Network(error)) if error.to_string() == "HTTP 404"));
    }
}
