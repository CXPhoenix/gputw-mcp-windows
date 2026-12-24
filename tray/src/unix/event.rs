//! Events between the threads of this process.

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

/// Rung by every event, so that one thread can wait for several of them.
static BELL: (Mutex<()>, Condvar) = (Mutex::new(()), Condvar::new());

/// Stays set once it is signaled.
#[derive(Default)]
pub struct Event(AtomicBool);

impl Event {
    /// Never fails. The result matches the event of Windows.
    pub fn is_set(&self) -> io::Result<bool> {
        Ok(self.happened())
    }

    pub fn happened(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }

    pub fn signal(&self) {
        self.0.store(true, Ordering::Release);
        // Whoever has just found the event unset is either still holding the lock or waiting.
        drop(BELL.0.lock().unwrap_or_else(PoisonError::into_inner));
        BELL.1.notify_all();
    }
}

/// Waits until `ready`, which may only look at events, or until `limit` has passed.
pub fn wait(limit: Duration, ready: impl Fn() -> bool) {
    let guard = BELL.0.lock().unwrap_or_else(PoisonError::into_inner);
    let _ = BELL.1.wait_timeout_while(guard, limit, |()| !ready());
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;
    use std::time::Instant;

    #[test]
    fn one_thread_waits_for_any_of_several_events() {
        let events = Arc::new([Event::default(), Event::default()]);
        let begun = Instant::now();
        let other = Arc::clone(&events);
        let signaler = thread::spawn(move || {
            thread::sleep(Duration::from_millis(50));
            other[1].signal();
        });
        wait(Duration::from_secs(20), || {
            events.iter().any(Event::happened)
        });
        assert!(begun.elapsed() < Duration::from_secs(10));
        assert!(!events[0].happened() && events[1].happened());
        signaler.join().unwrap();
        // Already set, so there is nothing to wait for.
        wait(Duration::from_secs(20), || events[1].happened());
        assert!(begun.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn waiting_ends_without_an_event() {
        wait(Duration::from_millis(20), || false);
    }
}
