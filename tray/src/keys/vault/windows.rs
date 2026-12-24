//! Windows Credential Manager, one generic credential for each secret.

use super::{invalid_secret, SystemVault, Vault};
use crate::keys::name::KeyName;
use crate::keys::secret::{zero_bytes, zero_wide, Secret};
use crate::win::{from_wide_ptr, wide};
use std::io;
use std::ptr::null_mut;
use std::slice;
use windows_sys::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_NOT_FOUND, ERROR_NO_SUCH_LOGON_SESSION,
};
use windows_sys::Win32::Security::Credentials::{
    CredDeleteW, CredEnumerateW, CredFree, CredReadW, CredWriteW, CREDENTIALW,
    CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC,
};

/// Credential Manager refuses service logons and some sandboxes with these errors.
pub fn is_unavailable(error: &io::Error) -> bool {
    matches!(
        error.raw_os_error(),
        Some(code) if code == ERROR_NO_SUCH_LOGON_SESSION as i32 || code == ERROR_ACCESS_DENIED as i32
    )
}

fn not_found(error: &io::Error) -> bool {
    error.raw_os_error() == Some(ERROR_NOT_FOUND as i32)
}

#[cfg(test)]
pub fn unavailable() -> io::Error {
    io::Error::from_raw_os_error(ERROR_NO_SUCH_LOGON_SESSION as i32)
}

/// A credential returned by CredReadW. Drop zeroes the blob before freeing it.
struct Credential(*mut CREDENTIALW);

impl Credential {
    fn blob(&self) -> &[u8] {
        let credential = unsafe { &*self.0 };
        if credential.CredentialBlob.is_null() {
            return &[];
        }
        unsafe {
            slice::from_raw_parts(
                credential.CredentialBlob,
                credential.CredentialBlobSize as usize,
            )
        }
    }
}

impl Drop for Credential {
    fn drop(&mut self) {
        unsafe {
            zero_blob(&*self.0);
            CredFree(self.0.cast_const().cast());
        }
    }
}

fn zero_blob(credential: &CREDENTIALW) {
    if !credential.CredentialBlob.is_null() {
        zero_bytes(unsafe {
            slice::from_raw_parts_mut(
                credential.CredentialBlob,
                credential.CredentialBlobSize as usize,
            )
        });
    }
}

impl Vault for SystemVault {
    fn read(&self, name: &KeyName) -> io::Result<Option<Secret>> {
        let target = wide(&self.target(name));
        let mut raw: *mut CREDENTIALW = null_mut();
        if unsafe { CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut raw) } == 0 {
            let error = io::Error::last_os_error();
            return if not_found(&error) {
                Ok(None)
            } else {
                Err(error)
            };
        }
        let credential = Credential(raw);
        let blob = credential.blob();
        if blob.is_empty() || !blob.len().is_multiple_of(2) {
            return Err(invalid_secret());
        }
        let mut units: Vec<u16> = blob
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        let text = String::from_utf16(&units);
        zero_wide(&mut units);
        Ok(Secret::new(text.map_err(|_| invalid_secret())?))
    }

    fn write(&self, name: &KeyName, secret: &Secret) -> io::Result<()> {
        let mut target = wide(&self.target(name));
        let mut user = wide(name.as_str());
        let mut comment = wide("GPUtw MCP");
        let mut blob: Vec<u8> = secret
            .expose()
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        let credential = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: target.as_mut_ptr(),
            Comment: comment.as_mut_ptr(),
            CredentialBlobSize: blob.len() as u32,
            CredentialBlob: blob.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            UserName: user.as_mut_ptr(),
            ..Default::default()
        };
        let written = unsafe { CredWriteW(&credential, 0) } != 0;
        let error = io::Error::last_os_error();
        zero_bytes(&mut blob);
        if written {
            Ok(())
        } else {
            Err(error)
        }
    }

    fn delete(&self, name: &KeyName) -> io::Result<bool> {
        let target = wide(&self.target(name));
        if unsafe { CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) } != 0 {
            return Ok(true);
        }
        let error = io::Error::last_os_error();
        if not_found(&error) {
            Ok(false)
        } else {
            Err(error)
        }
    }

    fn names(&self) -> io::Result<Vec<KeyName>> {
        let filter = wide(&format!("{}*", self.prefix));
        let mut count = 0;
        let mut list: *mut *mut CREDENTIALW = null_mut();
        if unsafe { CredEnumerateW(filter.as_ptr(), 0, &mut count, &mut list) } == 0 {
            let error = io::Error::last_os_error();
            return if not_found(&error) {
                Ok(Vec::new())
            } else {
                Err(error)
            };
        }
        let mut names = Vec::new();
        for index in 0..count as usize {
            let credential = unsafe { &**list.add(index) };
            zero_blob(credential);
            let target = unsafe { from_wide_ptr(credential.TargetName) };
            if let Some(name) = target.strip_prefix(&self.prefix).and_then(KeyName::parse) {
                names.push(name);
            }
        }
        unsafe { CredFree(list.cast_const().cast()) };
        names.sort();
        Ok(names)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sandbox_errors_count_as_unavailable() {
        assert!(is_unavailable(&io::Error::from_raw_os_error(1312)));
        assert!(is_unavailable(&io::Error::from_raw_os_error(5)));
        assert!(!is_unavailable(&io::Error::from_raw_os_error(1168)));
    }
}
