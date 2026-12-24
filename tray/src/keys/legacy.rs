//! `GPUTW_API_KEY` in the user environment of Windows (`HKCU\Environment`), the original
//! fallback. Other systems have no such place.

use crate::keys::secret::Secret;
use std::io;

#[cfg(windows)]
#[path = "legacy/windows.rs"]
mod system;

pub trait LegacyEnv {
    fn read(&self) -> Option<Secret>;
    fn remove(&self) -> io::Result<()>;
}

pub struct UserEnvironment;

#[cfg(unix)]
impl LegacyEnv for UserEnvironment {
    fn read(&self) -> Option<Secret> {
        None
    }

    fn remove(&self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
#[derive(Default)]
pub struct FakeLegacy {
    pub value: std::cell::RefCell<Option<String>>,
}

#[cfg(test)]
impl LegacyEnv for FakeLegacy {
    fn read(&self) -> Option<Secret> {
        self.value.borrow().clone().and_then(Secret::new)
    }

    fn remove(&self) -> io::Result<()> {
        self.value.borrow_mut().take();
        Ok(())
    }
}
