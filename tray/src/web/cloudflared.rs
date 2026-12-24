//! The one cloudflared this version runs, pinned in `cloudflared.json`. It is downloaded from
//! Cloudflare's GitHub releases when the user first wants a tunnel, and checked against its
//! SHA-256 every time before it runs.

use crate::http;
use crate::update::download::{data_folder, open_verified, store, Failure, Verified};
use crate::update::manifest::Installer;
use crate::updates::Version;
use serde_json::Value;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

pub const LICENSE_URL: &str = "https://github.com/cloudflare/cloudflared/blob/master/LICENSE";
const PREFIX: &str = "cloudflared-";

pub struct Pin {
    pub version: Version,
    pub file: Installer,
}

impl Pin {
    /// `None` only if `cloudflared.json` was broken when this was built.
    pub fn current() -> Option<Self> {
        Self::parse(include_bytes!("../../../cloudflared.json"))
    }

    fn parse(bytes: &[u8]) -> Option<Self> {
        let json: Value = serde_json::from_slice(bytes).ok()?;
        let text = json["version"].as_str()?;
        let version = Version::parse(text).filter(|version| version.to_string() == text)?;
        let sha256 = json["sha256"].as_str().filter(|hash| {
            hash.len() == 64
                && hash
                    .bytes()
                    .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        })?;
        Some(Self {
            version,
            file: Installer {
                size: json["size"].as_u64().filter(|&size| size > 0)?,
                sha256: sha256.to_owned(),
            },
        })
    }

    fn name(&self) -> String {
        format!("{PREFIX}{}", self.version)
    }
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
    open_verified(&folder.join(format!("{}.exe", pin.name())), &pin.file)
}

/// Quick, for the interface: whether a file is there, without checking its content.
pub fn is_present() -> bool {
    let path = pin().and_then(|pin| Ok(folder()?.join(format!("{}.exe", pin.name()))));
    path.is_ok_and(|path| path.is_file())
}

pub fn download(cancel: &AtomicBool, progress: &mut dyn FnMut(u64)) -> Result<Verified, Failure> {
    let pin = pin().map_err(Failure::File)?;
    let folder = folder().map_err(Failure::File)?;
    let path = format!(
        "/cloudflare/cloudflared/releases/download/{}/cloudflared-windows-amd64.exe",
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
    read: &mut crate::update::download::Reader,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64),
) -> Result<Verified, Failure> {
    // Other versions, and what an interrupted download left. Files in use stay.
    clean(folder, None);
    store(read, &pin.file, folder, &pin.name(), cancel, progress)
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

/// Deletes the programs of earlier versions of this app.
pub fn clean_old() {
    if let (Ok(pin), Ok(folder)) = (pin(), folder()) {
        clean(&folder, Some(&format!("{}.exe", pin.name())));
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
            file: Installer {
                size: content.len() as u64,
                sha256: hex_digest(content),
            },
        }
    }

    #[test]
    fn the_pin_in_this_build_is_valid() {
        let pin = Pin::current().expect("cloudflared.json is valid");
        assert!(pin.file.size > 10_000_000);
        assert!(Pin::parse(br#"{"version":"v1.2.3","size":1,"sha256":"00"}"#).is_none());
    }

    #[test]
    fn a_download_replaces_leftovers_and_a_changed_file_is_refused() {
        let test = TestDir::create();
        let folder = test.dir.root();
        fs::create_dir_all(folder).unwrap();
        for name in [
            "cloudflared-2025.1.1.exe",
            "cloudflared-2026.1.2.part",
            "cloudflared-2026.1.2.exe",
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
        assert_eq!(verified.path(), folder.join("cloudflared-2026.1.2.exe"));
        assert!(folder.join("empty.yml").exists());
        assert_eq!(fs::read_dir(folder).unwrap().count(), 2);
        assert!(fs::write(verified.path(), b"evil").is_err());

        let path = verified.path().to_owned();
        drop(verified);
        assert!(open_verified(&path, &pin.file).is_ok());
        fs::write(&path, b"evil").unwrap();
        assert!(matches!(
            open_verified(&path, &pin.file),
            Err(Failure::Mismatch)
        ));
    }
}
