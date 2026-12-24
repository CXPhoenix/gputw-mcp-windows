//! Small records that other processes of this account can read: a named section that Windows
//! removes with the process that made it.

use crate::win::{shared, wide, Handle, UserSecurity};
use std::io;
use std::marker::PhantomData;
use std::mem::size_of;
use std::sync::atomic::{AtomicU16, Ordering};
use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
use windows_sys::Win32::Storage::FileSystem::READ_CONTROL;
use windows_sys::Win32::System::Memory::{
    CreateFileMappingW, MapViewOfFile, OpenFileMappingW, UnmapViewOfFile, FILE_MAP, FILE_MAP_READ,
    FILE_MAP_WRITE, MEMORY_MAPPED_VIEW_ADDRESS, PAGE_READWRITE,
};

/// A type that can live in shared memory.
///
/// # Safety
///
/// All bit patterns, zeros among them, must be valid, and every access must be atomic,
/// because the other side is another process.
pub unsafe trait Record {}

/// A mapped view of one section.
pub struct View<T: Record> {
    address: MEMORY_MAPPED_VIEW_ADDRESS,
    record: PhantomData<T>,
}

// The view is only reached through `record`, whose accesses are atomic.
unsafe impl<T: Record> Send for View<T> {}
unsafe impl<T: Record> Sync for View<T> {}

impl<T: Record> View<T> {
    fn map(section: &Handle, access: FILE_MAP) -> io::Result<Self> {
        // Fails when the section is smaller than a record.
        let address = unsafe { MapViewOfFile(section.raw(), access, 0, 0, size_of::<T>()) };
        if address.Value.is_null() {
            return Err(io::Error::last_os_error());
        }
        Ok(Self {
            address,
            record: PhantomData,
        })
    }

    pub fn record(&self) -> &T {
        // Views are page aligned, at least one record long and zeroed when created.
        unsafe { &*self.address.Value.cast::<T>() }
    }
}

impl<T: Record> Drop for View<T> {
    fn drop(&mut self) {
        unsafe { UnmapViewOfFile(self.address) };
    }
}

/// Creates the section, or opens the one this account already has.
pub fn create<T: Record>(name: &str) -> io::Result<(Handle, View<T>)> {
    let security = UserSecurity::new()?;
    let section = shared(Handle::new(unsafe {
        CreateFileMappingW(
            INVALID_HANDLE_VALUE,
            &security.attributes(),
            PAGE_READWRITE,
            0,
            size_of::<T>() as u32,
            wide(name).as_ptr(),
        )
    })?)?;
    let view = View::map(&section, FILE_MAP_WRITE)?;
    Ok((section, view))
}

/// Opens a section of this account for reading.
pub fn open<T: Record>(name: &str) -> io::Result<View<T>> {
    let name = wide(name);
    let section =
        Handle::new(unsafe { OpenFileMappingW(FILE_MAP_READ | READ_CONTROL, 0, name.as_ptr()) })
            .and_then(shared)?;
    View::map(&section, FILE_MAP_READ)
}

/// Stores `text`, cut to fit, and ends it with NUL.
pub fn store_text(target: &[AtomicU16], text: &str) {
    let units = text
        .encode_utf16()
        .take(target.len().saturating_sub(1))
        .chain([0]);
    for (target, unit) in target.iter().zip(units) {
        target.store(unit, Ordering::Relaxed);
    }
}

pub fn load_text(source: &[AtomicU16]) -> String {
    let units: Vec<u16> = source
        .iter()
        .map(|unit| unit.load(Ordering::Relaxed))
        .take_while(|&unit| unit != 0)
        .collect();
    String::from_utf16_lossy(&units)
}
