//! Fetches the update information and the installer of a release.
//! `verified` stores and checks the installer.

use super::manifest::{Installer, INSTALLER_NAME};
use super::signature::PublicKey;
use super::{Refusal, MANIFEST_NAME, MAX_FILE, SIGNATURE_NAME};
use crate::http;
use crate::random;
use crate::updates::Version;
use crate::verified::{data_folder, store, Sink, PARTIAL};
pub use crate::verified::{Failure, Verified};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

/// Files this module creates start with this, so that `clean` leaves everything else alone.
const PREFIX: &str = "GPUtw-MCP-update-";
const COMPLETE: &str = "exe";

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
    let mut unique = [0; 8];
    random::fill(&mut unique).map_err(Failure::File)?;
    let name = format!("{PREFIX}{release}-{:016x}", u64::from_le_bytes(unique));
    store(
        &mut |sink| source.read(release, INSTALLER_NAME, sink),
        installer,
        folder,
        &name,
        cancel,
        progress,
    )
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

#[cfg(test)]
mod tests {
    use super::super::manifest::testing::sample;
    use super::super::signature::testing::KeyPair;
    use super::*;
    use crate::data::TestDir;
    use crate::sha256::hex_digest;
    use crate::verified::lock_if_unchanged;
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::fs::OpenOptions;
    use std::os::windows::fs::OpenOptionsExt;
    use std::sync::atomic::Ordering;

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
