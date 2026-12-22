//! ECDSA P-256 signatures over SHA-256, checked by Windows (CNG).

use crate::sha256;
use serde_json::Value;
use std::io;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{
    RtlNtStatusToDosError, NTSTATUS, STATUS_INVALID_SIGNATURE, STATUS_SUCCESS,
};
use windows_sys::Win32::Security::Cryptography::{
    BCryptCloseAlgorithmProvider, BCryptDestroyKey, BCryptImportKeyPair,
    BCryptOpenAlgorithmProvider, BCryptVerifySignature, BCRYPT_ALG_HANDLE, BCRYPT_ECCPUBLIC_BLOB,
    BCRYPT_ECDSA_P256_ALGORITHM, BCRYPT_ECDSA_PUBLIC_P256_MAGIC, BCRYPT_KEY_HANDLE,
};

/// `x` and `y` of the point, 32 bytes each, big-endian.
pub type PublicKey = [u8; 64];
/// `r` and `s`, 32 bytes each, big-endian.
pub type Signature = [u8; 64];

/// The keys this build trusts, from `update-keys.json`. There is no way to change them at
/// run time.
pub fn trusted_keys() -> Vec<PublicKey> {
    parse_keys(include_bytes!("../../../update-keys.json"))
}

pub(super) fn parse_keys(bytes: &[u8]) -> Vec<PublicKey> {
    let json: Value = serde_json::from_slice(bytes).unwrap_or_default();
    ["primary", "backup"]
        .iter()
        .filter_map(|name| parse_hex(json[name].as_str()?.as_bytes()))
        .collect()
}

/// The content of a `.sig` file: 128 hexadecimal digits and at most one line ending.
pub fn parse_signature(bytes: &[u8]) -> Option<Signature> {
    let text = bytes.strip_suffix(b"\n").unwrap_or(bytes);
    parse_hex(text.strip_suffix(b"\r").unwrap_or(text))
}

fn parse_hex(text: &[u8]) -> Option<[u8; 64]> {
    if text.len() != 128 {
        return None;
    }
    let digit = |byte: u8| char::from(byte).to_digit(16);
    let mut bytes = [0; 64];
    for (target, pair) in bytes.iter_mut().zip(text.chunks_exact(2)) {
        *target = (digit(pair[0])? * 16 + digit(pair[1])?) as u8;
    }
    Some(bytes)
}

fn check(status: NTSTATUS) -> io::Result<()> {
    if status == STATUS_SUCCESS {
        return Ok(());
    }
    Err(io::Error::from_raw_os_error(
        unsafe { RtlNtStatusToDosError(status) } as i32,
    ))
}

struct Algorithm(BCRYPT_ALG_HANDLE);

impl Algorithm {
    fn open() -> io::Result<Self> {
        let mut algorithm = null_mut();
        check(unsafe {
            BCryptOpenAlgorithmProvider(&mut algorithm, BCRYPT_ECDSA_P256_ALGORITHM, null(), 0)
        })?;
        Ok(Self(algorithm))
    }
}

impl Drop for Algorithm {
    fn drop(&mut self) {
        unsafe { BCryptCloseAlgorithmProvider(self.0, 0) };
    }
}

struct Key(BCRYPT_KEY_HANDLE);

impl Key {
    fn import(algorithm: &Algorithm, public: &PublicKey) -> io::Result<Self> {
        // BCRYPT_ECCKEY_BLOB: the magic, the size of one coordinate, then the point.
        let mut blob = Vec::with_capacity(72);
        blob.extend_from_slice(&BCRYPT_ECDSA_PUBLIC_P256_MAGIC.to_le_bytes());
        blob.extend_from_slice(&32u32.to_le_bytes());
        blob.extend_from_slice(public);
        let mut key = null_mut();
        check(unsafe {
            BCryptImportKeyPair(
                algorithm.0,
                null_mut(),
                BCRYPT_ECCPUBLIC_BLOB,
                &mut key,
                blob.as_ptr(),
                blob.len() as u32,
                0,
            )
        })?;
        Ok(Self(key))
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        unsafe { BCryptDestroyKey(self.0) };
    }
}

/// Whether one of `keys` signed exactly `data`. A key that Windows rejects is an error: it
/// means the build is wrong, not the signature.
pub fn is_signed(data: &[u8], signature: &Signature, keys: &[PublicKey]) -> io::Result<bool> {
    let digest = sha256::digest(data);
    let algorithm = Algorithm::open()?;
    for public in keys {
        let key = Key::import(&algorithm, public)?;
        match unsafe {
            BCryptVerifySignature(
                key.0,
                null(),
                digest.as_ptr(),
                digest.len() as u32,
                signature.as_ptr(),
                signature.len() as u32,
                0,
            )
        } {
            STATUS_SUCCESS => return Ok(true),
            STATUS_INVALID_SIGNATURE => {}
            status => check(status)?,
        }
    }
    Ok(false)
}

#[cfg(test)]
pub mod testing {
    use super::*;
    use windows_sys::Win32::Security::Cryptography::{
        BCryptExportKey, BCryptFinalizeKeyPair, BCryptGenerateKeyPair, BCryptSignHash,
    };

    /// A throwaway key pair that never leaves this process.
    pub struct KeyPair {
        key: Key,
        _algorithm: Algorithm,
    }

    impl KeyPair {
        pub fn generate() -> Self {
            let algorithm = Algorithm::open().unwrap();
            let mut key = null_mut();
            check(unsafe { BCryptGenerateKeyPair(algorithm.0, &mut key, 256, 0) }).unwrap();
            let key = Key(key);
            check(unsafe { BCryptFinalizeKeyPair(key.0, 0) }).unwrap();
            Self {
                key,
                _algorithm: algorithm,
            }
        }

        pub fn public(&self) -> PublicKey {
            let (mut blob, mut size) = ([0u8; 72], 0);
            check(unsafe {
                BCryptExportKey(
                    self.key.0,
                    null_mut(),
                    BCRYPT_ECCPUBLIC_BLOB,
                    blob.as_mut_ptr(),
                    72,
                    &mut size,
                    0,
                )
            })
            .unwrap();
            assert_eq!(size, 72);
            blob[8..].try_into().unwrap()
        }

        /// The content of a `.sig` file for `data`.
        pub fn sign(&self, data: &[u8]) -> Vec<u8> {
            let digest = sha256::digest(data);
            let (mut signature, mut size) = ([0u8; 64], 0);
            check(unsafe {
                BCryptSignHash(
                    self.key.0,
                    null(),
                    digest.as_ptr(),
                    32,
                    signature.as_mut_ptr(),
                    64,
                    &mut size,
                    0,
                )
            })
            .unwrap();
            let hex: String = signature.iter().map(|byte| format!("{byte:02x}")).collect();
            format!("{hex}\n").into_bytes()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signatures_are_exactly_128_digits() {
        let digits = "0f".repeat(64);
        assert_eq!(parse_signature(digits.as_bytes()), Some([15; 64]));
        assert_eq!(
            parse_signature(format!("{digits}\r\n").as_bytes()),
            Some([15; 64])
        );
        for text in [
            "0f".repeat(63),
            format!("{digits}0"),
            format!("{digits}\n\n"),
            format!(" {digits}"),
            "+f".repeat(64),
            "0g".repeat(64),
        ] {
            assert_eq!(parse_signature(text.as_bytes()), None, "{text}");
        }
    }

    #[test]
    fn missing_keys_are_skipped() {
        assert!(parse_keys(br#"{"primary": null, "backup": null}"#).is_empty());
        let key = "ab".repeat(64);
        let keys = parse_keys(format!(r#"{{"primary": "{key}", "backup": null}}"#).as_bytes());
        assert_eq!(keys, [[0xab; 64]]);
    }

    /// A malformed, missing or misnamed key would silently lose its trust, and launchers
    /// already installed could not be repaired.
    #[test]
    fn every_key_in_this_build_is_usable() {
        let json: Value = serde_json::from_slice(include_bytes!("../../../update-keys.json"))
            .expect("update-keys.json is JSON");
        let names: Vec<&String> = json.as_object().unwrap().keys().collect();
        assert_eq!(names, ["backup", "primary"]);
        let keys = trusted_keys();
        // Both keys, or neither before the first release with in-app updates.
        let expected = if json["primary"].is_null() && json["backup"].is_null() {
            0
        } else {
            2
        };
        assert_eq!(keys.len(), expected);
        let algorithm = Algorithm::open().unwrap();
        for key in &keys {
            Key::import(&algorithm, key).unwrap();
        }
        assert!(keys.len() < 2 || keys[0] != keys[1]);
    }
}
