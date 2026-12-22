//! Decides whether a release of this launcher can be trusted (docs/adr/0006).
//!
//! Every release carries `gputw-mcp-update.json`, which names the installer and its SHA-256,
//! and a signature over the exact bytes of that file. The signature is checked before
//! anything in the file is read.

pub mod download;
pub mod install;
pub mod manifest;
pub mod signature;
#[cfg(feature = "update-test")]
pub mod test_source;

use crate::updates::Version;
use manifest::Installer;
use signature::PublicKey;
use std::fmt;
use std::io;

pub const MANIFEST_NAME: &str = "gputw-mcp-update.json";
pub const SIGNATURE_NAME: &str = "gputw-mcp-update.json.sig";
/// The most either file may hold.
pub const MAX_FILE: usize = 65_536;

/// Why update information was refused.
#[derive(Debug)]
pub enum Refusal {
    /// This build has no usable public key, so it can trust nothing.
    NoKeys,
    TooLarge,
    /// Not signed by a trusted key, or changed afterwards.
    Signature,
    /// Signed, but not something this version understands.
    Manifest(&'static str),
    /// Signed for another version than the release it came from.
    OtherVersion,
    /// Not newer than the running version.
    NotNewer,
    /// Windows could not do the check.
    System(io::Error),
}

impl fmt::Display for Refusal {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::NoKeys => output.write_str("no trusted update key in this build"),
            Refusal::TooLarge => output.write_str("update information is too large"),
            Refusal::Signature => output.write_str("update information has no valid signature"),
            Refusal::Manifest(field) => write!(output, "unsupported update information ({field})"),
            Refusal::OtherVersion => output.write_str("update information is for another version"),
            Refusal::NotNewer => output.write_str("the update is not newer than this version"),
            Refusal::System(error) => write!(output, "could not check the signature: {error}"),
        }
    }
}

impl std::error::Error for Refusal {}

/// The keys this build trusts.
pub fn keys() -> Vec<PublicKey> {
    #[cfg(feature = "update-test")]
    return test_source::keys();
    #[cfg(not(feature = "update-test"))]
    signature::trusted_keys()
}

/// Where this build gets updates from.
pub fn source() -> &'static dyn download::Source {
    #[cfg(feature = "update-test")]
    return &test_source::Folder;
    #[cfg(not(feature = "update-test"))]
    &download::GitHub
}

/// The installer of release `release`, if a trusted key signed `manifest` for that release
/// and it is newer than `current`.
pub fn verify(
    manifest: &[u8],
    signature: &[u8],
    keys: &[PublicKey],
    release: Version,
    current: Version,
) -> Result<Installer, Refusal> {
    if manifest.len() > MAX_FILE || signature.len() > MAX_FILE {
        return Err(Refusal::TooLarge);
    }
    if keys.is_empty() {
        return Err(Refusal::NoKeys);
    }
    let signature = signature::parse_signature(signature).ok_or(Refusal::Signature)?;
    if !signature::is_signed(manifest, &signature, keys).map_err(Refusal::System)? {
        return Err(Refusal::Signature);
    }
    let (version, installer) = manifest::parse(manifest).map_err(Refusal::Manifest)?;
    if version != release {
        return Err(Refusal::OtherVersion);
    }
    if version <= current {
        return Err(Refusal::NotNewer);
    }
    Ok(installer)
}

#[cfg(test)]
mod tests {
    use super::signature::testing::KeyPair;
    use super::*;

    fn version(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    fn manifest(version: &str) -> Vec<u8> {
        manifest::testing::sample(version).to_string().into_bytes()
    }

    #[test]
    fn a_signed_newer_release_is_accepted() {
        let key = KeyPair::generate();
        let bytes = manifest("0.7.0");
        let installer = verify(
            &bytes,
            &key.sign(&bytes),
            &[key.public()],
            version("0.7.0"),
            version("0.6.0"),
        )
        .unwrap();
        assert_eq!(installer.size, 24_842_446);
    }

    /// Made by `sign-update.ps1` with a throwaway key, so both sides agree on the format.
    #[test]
    fn files_from_the_signing_script_are_accepted() {
        let key = signature::parse_signature(include_bytes!("testdata/public-key.txt")).unwrap();
        let installer = verify(
            include_bytes!("testdata/gputw-mcp-update.json"),
            include_bytes!("testdata/gputw-mcp-update.json.sig"),
            &[key],
            version("0.5.1"),
            version("0.5.0"),
        )
        .unwrap();
        assert_eq!(installer.size, 24_845_468);
    }

    #[test]
    fn changing_any_byte_breaks_the_signature() {
        let key = KeyPair::generate();
        let bytes = manifest("0.7.0");
        let signature = key.sign(&bytes);
        let check = |bytes: &[u8], signature: &[u8]| {
            verify(
                bytes,
                signature,
                &[key.public()],
                version("0.7.0"),
                version("0.6.0"),
            )
        };
        for index in 0..bytes.len() {
            let mut changed = bytes.clone();
            changed[index] ^= 1;
            assert!(
                matches!(check(&changed, &signature), Err(Refusal::Signature)),
                "{index}"
            );
        }
        for index in 0..128 {
            let mut changed = signature.clone();
            changed[index] = if changed[index] == b'0' { b'1' } else { b'0' };
            assert!(
                matches!(check(&bytes, &changed), Err(Refusal::Signature)),
                "{index}"
            );
        }
        let mut longer = bytes.clone();
        longer.push(b'\n');
        assert!(matches!(
            check(&longer, &signature),
            Err(Refusal::Signature)
        ));
        assert!(matches!(check(&bytes, b""), Err(Refusal::Signature)));
        assert!(matches!(
            check(&vec![b' '; MAX_FILE + 1], &signature),
            Err(Refusal::TooLarge)
        ));
    }

    #[test]
    fn only_trusted_keys_count() {
        let (trusted, other) = (KeyPair::generate(), KeyPair::generate());
        let bytes = manifest("0.7.0");
        let check = |keys: &[PublicKey]| {
            verify(
                &bytes,
                &other.sign(&bytes),
                keys,
                version("0.7.0"),
                version("0.6.0"),
            )
        };
        assert!(matches!(
            check(&[trusted.public()]),
            Err(Refusal::Signature)
        ));
        assert!(matches!(check(&[]), Err(Refusal::NoKeys)));
    }

    #[test]
    fn old_and_relabelled_releases_are_refused() {
        let key = KeyPair::generate();
        let bytes = manifest("0.7.0");
        let signature = key.sign(&bytes);
        let check = |release, current| {
            verify(
                &bytes,
                &signature,
                &[key.public()],
                version(release),
                version(current),
            )
        };
        for current in ["0.7.0", "0.7.1", "1.0.0"] {
            assert!(
                matches!(check("0.7.0", current), Err(Refusal::NotNewer)),
                "{current}"
            );
        }
        // An old installer published under a newer tag.
        assert!(matches!(
            check("0.9.0", "0.6.0"),
            Err(Refusal::OtherVersion)
        ));
    }

    #[test]
    fn clients_that_skipped_the_key_change_still_accept_later_releases() {
        let (primary, backup) = (KeyPair::generate(), KeyPair::generate());
        let old_client = [primary.public(), backup.public()];
        // After the primary key is lost, the backup key signs every later release.
        for release in ["0.8.0", "0.9.0", "1.0.0"] {
            let bytes = manifest(release);
            assert!(verify(
                &bytes,
                &backup.sign(&bytes),
                &old_client,
                version(release),
                version("0.7.0")
            )
            .is_ok());
        }
    }
}
