//! The record lives in shared memory for the reason given in `connections`: a file could end
//! up in a copy that only a packaged client sees.

use super::Status;
use crate::shared_memory::{self, View};
use crate::win::Handle;
use std::io;
use std::sync::atomic::{fence, AtomicU16, AtomicU32, Ordering};

const TEXT_UNITS: usize = 512;

/// Odd while the text changes, so a reader notices and tries again.
#[repr(C)]
struct Record {
    sequence: AtomicU32,
    text: [AtomicU16; TEXT_UNITS],
}

// Atomics only.
unsafe impl shared_memory::Record for Record {}

fn section_name(suffix: &str) -> String {
    format!("Local\\GPUtwMcp.WebState{suffix}")
}

/// Published until it is dropped or the process ends. Only one process may have one.
pub struct Publisher {
    view: View<Record>,
    _section: Handle,
}

impl Publisher {
    pub fn new(suffix: &str, status: &Status) -> io::Result<Self> {
        let (section, view) = shared_memory::create(&section_name(suffix))?;
        let publisher = Self {
            view,
            _section: section,
        };
        publisher.publish(status);
        Ok(publisher)
    }

    /// Only one thread may call this at a time.
    pub fn publish(&self, status: &Status) {
        let record = self.view.record();
        // A reader can keep the section of an ended process alive with an odd number.
        let before = record.sequence.load(Ordering::Relaxed) & !1;
        record
            .sequence
            .store(before.wrapping_add(1), Ordering::Relaxed);
        fence(Ordering::Release);
        shared_memory::store_text(&record.text, &status.encode());
        record
            .sequence
            .store(before.wrapping_add(2), Ordering::Release);
    }
}

pub fn read(suffix: &str) -> Option<Status> {
    let view = shared_memory::open::<Record>(&section_name(suffix)).ok()?;
    let record = view.record();
    for _ in 0..1_000 {
        let before = record.sequence.load(Ordering::Acquire);
        if before != 0 && before.is_multiple_of(2) {
            let text = shared_memory::load_text(&record.text);
            fence(Ordering::Acquire);
            if record.sequence.load(Ordering::Relaxed) == before {
                return Status::decode(&text);
            }
        }
        std::thread::yield_now();
    }
    None
}
