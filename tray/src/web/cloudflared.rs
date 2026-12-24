//! The one cloudflared this version runs, pinned in `cloudflared.json`. It is downloaded from
//! Cloudflare's GitHub releases when the user first wants a tunnel, and checked against its
//! SHA-256 every time before it runs.

#[cfg(unix)]
use crate::data::create_private;
use crate::http;
use crate::package;
#[cfg(unix)]
use crate::unix::lockfile::{self, Lock};
use crate::updates::Version;
use crate::verified::{
    data_folder, open_verified, store, Expected, Failure, Reader, Sink, Verified,
};
use serde_json::Value;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::AtomicBool;
#[cfg(unix)]
use std::time::Duration;

pub const LICENSE_URL: &str = "https://github.com/cloudflare/cloudflared/blob/master/LICENSE";
const PREFIX: &str = "cloudflared-";
/// The file for this system in a release of cloudflared.
const ASSET: &str = match (
    cfg!(windows),
    cfg!(target_os = "macos"),
    cfg!(target_arch = "aarch64"),
) {
    (true, _, _) => "cloudflared-windows-amd64.exe",
    (_, true, false) => "cloudflared-darwin-amd64.tgz",
    (_, true, true) => "cloudflared-darwin-arm64.tgz",
    (_, _, false) => "cloudflared-linux-amd64",
    (_, _, true) => "cloudflared-linux-arm64",
};

pub struct Pin {
    pub version: Version,
    pub file: Expected,
    /// The program inside, where Cloudflare offers only an archive.
    pub program: Option<Expected>,
}

impl Pin {
    /// `None` only if `cloudflared.json` was broken when this was built.
    pub fn current() -> Option<Self> {
        Self::parse(
            include_bytes!("../../../cloudflared.json"),
            package::PLATFORM,
        )
    }

    fn parse(bytes: &[u8], platform: &str) -> Option<Self> {
        let json: Value = serde_json::from_slice(bytes).ok()?;
        let text = json["version"].as_str()?;
        let version = Version::parse(text).filter(|version| version.to_string() == text)?;
        let file = &json["files"][platform];
        let program = &file["program"];
        Some(Self {
            version,
            file: expected(file)?,
            program: match program {
                Value::Null => None,
                program => Some(expected(program)?),
            },
        })
    }

    /// What `installed` finds.
    fn program(&self) -> &Expected {
        self.program.as_ref().unwrap_or(&self.file)
    }

    fn name(&self) -> String {
        format!("{PREFIX}{}", self.version)
    }
}

fn expected(json: &Value) -> Option<Expected> {
    let sha256 = json["sha256"].as_str().filter(|hash| {
        hash.len() == 64
            && hash
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    })?;
    Some(Expected {
        size: json["size"].as_u64().filter(|&size| size > 0)?,
        sha256: sha256.to_owned(),
    })
}

fn pin() -> io::Result<Pin> {
    Pin::current().ok_or_else(|| io::Error::other("cloudflared.json is invalid"))
}

pub fn folder() -> io::Result<PathBuf> {
    Ok(data_folder()?.join("cloudflared"))
}

/// The downloaded program, locked against changes for as long as the value lives.
pub fn installed() -> Result<Verified, Failure> {
    let pin = pin().map_err(Failure::File)?;
    let folder = folder().map_err(Failure::File)?;
    open_verified(&folder.join(package::program(&pin.name())), pin.program())
}

/// Quick, for the interface: whether a file is there, without checking its content.
pub fn is_present() -> bool {
    let path = pin().and_then(|pin| Ok(folder()?.join(package::program(&pin.name()))));
    path.is_ok_and(|path| path.is_file())
}

pub fn download(cancel: &AtomicBool, progress: &mut dyn FnMut(u64)) -> Result<Verified, Failure> {
    let pin = pin().map_err(Failure::File)?;
    let folder = folder().map_err(Failure::File)?;
    // On Windows, the file of a running download cannot be deleted.
    #[cfg(unix)]
    let _lock = {
        let lock = download_lock(DOWNLOAD_WAIT).map_err(Failure::File)?;
        // The download this one has waited for.
        if let Ok(program) = installed() {
            return Ok(program);
        }
        lock
    };
    let path = format!(
        "/cloudflare/cloudflared/releases/download/{}/{ASSET}",
        pin.version
    );
    fetch(
        &pin,
        &folder,
        &mut |sink| http::download("github.com", &path, sink),
        cancel,
        progress,
    )
}

fn fetch(
    pin: &Pin,
    folder: &Path,
    read: &mut Reader,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64),
) -> Result<Verified, Failure> {
    // Other versions, and what an interrupted download left. Files in use stay.
    clean(folder, None);
    let Some(program) = &pin.program else {
        return store(read, &pin.file, folder, &pin.name(), cancel, progress);
    };
    let archive = store(
        read,
        &pin.file,
        folder,
        &format!("{}-archive", pin.name()),
        cancel,
        progress,
    )?;
    let result = store(
        &mut |sink| unpack(archive.path(), sink),
        program,
        folder,
        &pin.name(),
        cancel,
        &mut |_| {},
    );
    archive.discard();
    result
}

/// Hands the program in an archive of Cloudflare to `sink`, with the `tar` of macOS.
fn unpack(archive: &Path, sink: &mut Sink) -> io::Result<()> {
    let mut tar = Command::new("tar")
        .arg("-xzOf")
        .arg(archive)
        .arg("cloudflared")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let mut output = tar.stdout.take().expect("piped stdout");
    let mut buffer = [0; 65_536];
    let copied = loop {
        match output.read(&mut buffer) {
            Ok(0) => break Ok(()),
            Ok(count) => {
                if let Err(error) = sink(&buffer[..count]) {
                    break Err(error);
                }
            }
            Err(error) => break Err(error),
        }
    };
    drop(output);
    let status = tar.wait()?;
    copied?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other("the archive could not be unpacked"))
    }
}

/// Deletes the downloaded programs, except the one called `keep`.
fn clean(folder: &Path, keep: Option<&str>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if name.starts_with(PREFIX) && Some(name) != keep {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// How long a download waits for one that is already running.
#[cfg(unix)]
const DOWNLOAD_WAIT: Duration = Duration::from_secs(600);

#[cfg(unix)]
fn download_lock(limit: Duration) -> io::Result<Lock> {
    let run = data_folder()?.join(lockfile::FOLDER);
    create_private(&run)?;
    Lock::acquire(&run.join("download.lock"), limit)
}

/// Deletes the programs of earlier versions of this app.
pub fn clean_old() {
    #[cfg(unix)]
    let Ok(_lock) = download_lock(Duration::ZERO) else {
        return;
    };
    if let (Ok(pin), Ok(folder)) = (pin(), folder()) {
        clean(&folder, Some(&package::program(&pin.name())));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::TestDir;
    use crate::sha256::hex_digest;

    fn pin_for(content: &[u8]) -> Pin {
        Pin {
            version: Version::parse("2026.1.2").unwrap(),
            file: Expected {
                size: content.len() as u64,
                sha256: hex_digest(content),
            },
            program: None,
        }
    }

    #[test]
    fn the_pin_in_this_build_is_valid() {
        let pin = Pin::current().expect("cloudflared.json is valid");
        assert!(pin.file.size > 10_000_000);
        assert_eq!(pin.program.is_some(), cfg!(target_os = "macos"));
        let all = include_bytes!("../../../cloudflared.json");
        for (platform, archive) in [
            ("windows-x64", false),
            ("linux-x64", false),
            ("linux-arm64", false),
            ("macos-x64", true),
            ("macos-arm64", true),
        ] {
            let pin = Pin::parse(all, platform).unwrap_or_else(|| panic!("{platform}"));
            assert_eq!(pin.program.is_some(), archive, "{platform}");
        }
        let hash = "0".repeat(64);
        let parse = |version: &str, hash: &str| {
            let json = format!(
                r#"{{"version":"{version}","files":{{"x":{{"size":1,"sha256":"{hash}"}}}}}}"#
            );
            Pin::parse(json.as_bytes(), "x")
        };
        assert!(parse("1.2.3", &hash).is_some());
        assert!(parse("v1.2.3", &hash).is_none());
        assert!(parse("1.2.3", "00").is_none());
    }

    #[test]
    fn a_download_replaces_leftovers_and_a_changed_file_is_refused() {
        let test = TestDir::create();
        let folder = test.dir.root();
        fs::create_dir_all(folder).unwrap();
        for name in [
            &package::program("cloudflared-2025.1.1"),
            "cloudflared-2026.1.2.part",
            &package::program("cloudflared-2026.1.2"),
            "empty.yml",
        ] {
            fs::write(folder.join(name), b"old").unwrap();
        }
        let content = b"new program";
        let pin = pin_for(content);
        let verified = fetch(
            &pin,
            folder,
            &mut |sink| sink(content),
            &AtomicBool::new(false),
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(
            verified.path(),
            folder.join(package::program("cloudflared-2026.1.2"))
        );
        assert!(folder.join("empty.yml").exists());
        assert_eq!(fs::read_dir(folder).unwrap().count(), 2);
        assert!(fs::write(verified.path(), b"evil").is_err());

        let path = verified.path().to_owned();
        drop(verified);
        // Elsewhere the file is only marked as read-only.
        #[cfg(unix)]
        fs::remove_file(&path).unwrap();
        #[cfg(windows)]
        assert!(open_verified(&path, &pin.file).is_ok());
        fs::write(&path, b"evil").unwrap();
        assert!(matches!(
            open_verified(&path, &pin.file),
            Err(Failure::Mismatch)
        ));
    }

    #[cfg(unix)]
    #[test]
    fn a_program_in_an_archive_is_checked_too() {
        let test = TestDir::create();
        let folder = test.dir.root().join("programs");
        let source = test.dir.root().join("source");
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join("cloudflared"), b"new program").unwrap();
        let packed = Command::new("tar")
            .arg("-czf")
            .arg("program.tgz")
            .arg("cloudflared")
            .current_dir(&source)
            .status()
            .unwrap();
        assert!(packed.success());
        let archive = fs::read(source.join("program.tgz")).unwrap();
        let get = |program: &[u8]| {
            let pin = Pin {
                program: Some(pin_for(program).file),
                ..pin_for(&archive)
            };
            fetch(
                &pin,
                &folder,
                &mut |sink| sink(&archive),
                &AtomicBool::new(false),
                &mut |_| {},
            )
        };
        let verified = get(b"new program").unwrap();
        assert_eq!(fs::read(verified.path()).unwrap(), b"new program");
        // The archive is gone.
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
        drop(verified);
        assert!(matches!(get(b"old program"), Err(Failure::Mismatch)));
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
    }
}
