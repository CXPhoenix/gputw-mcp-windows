//! The record is a file that its owner keeps locked.

use super::Status;
use crate::unix::lockfile::{self, Owned};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

const FILE: &str = "web-status";

/// Published until it is dropped or the process ends. Only one process may have one.
pub struct Publisher {
    path: PathBuf,
    current: Mutex<Owned>,
}

impl Publisher {
    pub fn new(suffix: &str, status: &Status) -> io::Result<Self> {
        let path = lockfile::folder(suffix)?.join(FILE);
        let current = Mutex::new(write(&path, status)?);
        Ok(Self { path, current })
    }

    /// If the file cannot be written, readers keep seeing the last status.
    pub fn publish(&self, status: &Status) {
        let mut current = self.current.lock().unwrap_or_else(PoisonError::into_inner);
        if let Ok(next) = write(&self.path, status) {
            *current = next;
        }
    }
}

fn write(path: &Path, status: &Status) -> io::Result<Owned> {
    Owned::create(path, &status.encode())
}

pub fn read(suffix: &str) -> Option<Status> {
    let path = lockfile::folder(suffix).ok()?.join(FILE);
    Status::decode(&lockfile::read(&path)?)
}
