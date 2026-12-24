//! Random bytes from the system.

use std::io;

#[cfg(windows)]
pub fn fill(bytes: &mut [u8]) -> io::Result<()> {
    use windows_sys::Win32::Security::Cryptography::{
        BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG,
    };
    let status = unsafe {
        BCryptGenRandom(
            std::ptr::null_mut(),
            bytes.as_mut_ptr(),
            bytes.len() as u32,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    if status != 0 {
        return Err(io::Error::other("Windows could not create random bytes"));
    }
    Ok(())
}

/// At most 256 bytes at a time, which both calls deliver whole.
#[cfg(unix)]
pub fn fill(bytes: &mut [u8]) -> io::Result<()> {
    #[cfg(target_os = "linux")]
    let done = unsafe { libc::getrandom(bytes.as_mut_ptr().cast(), bytes.len(), 0) }
        == bytes.len() as libc::ssize_t;
    #[cfg(target_os = "macos")]
    let done = unsafe { libc::getentropy(bytes.as_mut_ptr().cast(), bytes.len()) } == 0;
    if !done {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
