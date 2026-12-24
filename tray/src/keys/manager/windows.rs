use super::LOCK_WAIT;
use crate::data::DataDir;
use crate::instance;
use crate::win::{shared, wide, Handle};
use std::io;
use std::ptr::null;
use windows_sys::Win32::Foundation::{WAIT_ABANDONED, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows_sys::Win32::System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject};

/// Serializes read-modify-write of `keys.json` across every `--stdio` process, the CLI and
/// the manager window. The mutex is recursive, so `update` may call `load` while holding it.
pub struct KeysLock(Handle);

impl KeysLock {
    pub fn acquire(_dir: &DataDir) -> io::Result<Self> {
        let name = wide(&format!("Local\\GPUtwMcp.Keys{}", instance::suffix()?));
        let mutex = shared(Handle::new(unsafe {
            CreateMutexW(null(), 0, name.as_ptr())
        })?)?;
        match unsafe { WaitForSingleObject(mutex.raw(), LOCK_WAIT.as_millis() as u32) } {
            WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(Self(mutex)),
            WAIT_TIMEOUT => Err(io::Error::from(io::ErrorKind::TimedOut)),
            _ => Err(io::Error::last_os_error()),
        }
    }
}

impl Drop for KeysLock {
    fn drop(&mut self) {
        unsafe { ReleaseMutex(self.0.raw()) };
    }
}
