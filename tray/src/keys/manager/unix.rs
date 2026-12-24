use super::LOCK_WAIT;
use crate::data::{create_private, DataDir};
use crate::unix::lockfile::{Lock, FOLDER};
use std::io;

/// Serializes read-modify-write of `keys.json` across every `--stdio` process and the CLI.
/// Unlike the mutex on Windows it is not recursive, so nothing may ask for it twice.
pub struct KeysLock(#[allow(dead_code)] Lock);

impl KeysLock {
    pub fn acquire(dir: &DataDir) -> io::Result<Self> {
        let folder = dir.root().join(FOLDER);
        create_private(&folder)?;
        Lock::acquire(&folder.join("keys.lock"), LOCK_WAIT).map(Self)
    }
}
