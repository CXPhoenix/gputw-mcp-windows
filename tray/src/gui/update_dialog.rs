//! Asks before an update, then downloads and checks its installer.

use crate::gui::form::{run_modal, Controls, Form};
use crate::launch;
use crate::text::{fill, t};
use crate::update::download::{self, Failure, Verified};
use crate::update::manifest::Installer;
use crate::update::{self, download::Source};
use crate::updates::{self, Version, APP_VERSION, DOWNLOAD_URL};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Controls::{PBM_SETPOS, PBM_SETRANGE32, PROGRESS_CLASSW};
use windows_sys::Win32::UI::WindowsAndMessaging::{SendMessageW, BN_CLICKED, IDCANCEL, IDOK};

const VERSIONS: i32 = 400;
const EFFECTS: i32 = 401;
const STATUS: i32 = 402;
const PROGRESS: i32 = 403;
const PAGE: i32 = 404;
const WIDTH: i32 = 460;
const TICK_MS: u32 = 100;
/// Steps of the progress bar.
const STEPS: u64 = 1_000;

enum Event {
    Current,
    Found(Version, Installer),
    Ready(Verified),
    Failed(Failure),
}

struct Update<'a> {
    folder: &'a Path,
    sender: Sender<Event>,
    events: Receiver<Event>,
    cancel: Arc<AtomicBool>,
    /// Bytes downloaded so far, while a download runs.
    received: Arc<AtomicU64>,
    downloading: bool,
    found: Option<(Version, Installer)>,
    result: Option<Verified>,
}

/// Looks up the newest version and its signed description.
fn look() -> Event {
    let latest = match updates::latest_app() {
        Ok(latest) => latest,
        Err(error) => return Event::Failed(Failure::Network(error)),
    };
    let Some(current) = Version::parse(APP_VERSION).filter(|current| latest > *current) else {
        return Event::Current;
    };
    match download::describe(update::source(), &update::keys(), latest, current) {
        Ok(installer) => Event::Found(latest, installer),
        Err(failure) => Event::Failed(failure),
    }
}

fn fetch(
    source: &dyn Source,
    (version, installer): (Version, Installer),
    folder: &Path,
    cancel: &AtomicBool,
    received: &AtomicU64,
    events: &Sender<Event>,
) {
    let result = download::fetch(source, version, &installer, folder, cancel, &mut |bytes| {
        received.store(bytes, Ordering::Relaxed);
    });
    let event = match result {
        Ok(verified) => Event::Ready(verified),
        Err(failure) => Event::Failed(failure),
    };
    // The dialog was closed in the meantime.
    if let Err(mpsc::SendError(Event::Ready(verified))) = events.send(event) {
        verified.discard();
    }
}

fn megabytes(bytes: u64) -> String {
    format!("{:.1}", bytes as f64 / 1_048_576.0)
}

fn failure_text(failure: &Failure) -> String {
    let text = t();
    let (template, error) = match failure {
        Failure::Cancelled => return text.cli_cancelled.to_owned(),
        Failure::Network(error) => (text.update_failed_network, error.to_string()),
        Failure::Refused(_) | Failure::Mismatch => (text.update_failed_check, failure.to_string()),
        Failure::File(error) => (text.update_failed_file, error.to_string()),
    };
    fill(template, &[("error", &error)])
}

impl Update<'_> {
    fn in_background(&self, name: &str, work: impl FnOnce(Sender<Event>) + Send + 'static) {
        let sender = self.sender.clone();
        let started = thread::Builder::new()
            .name(name.into())
            .spawn(move || work(sender));
        if let Err(error) = started {
            let _ = self.sender.send(Event::Failed(Failure::File(error)));
        }
    }

    fn handle(&mut self, ui: &Controls, event: Event) -> Option<bool> {
        let text = t();
        match event {
            Event::Current => ui.set_text(STATUS, text.update_is_current),
            Event::Found(version, installer) => {
                let values = [("version", APP_VERSION), ("latest", &version.to_string())];
                ui.set_text(VERSIONS, &fill(text.update_versions_line, &values));
                let size = megabytes(installer.size);
                ui.set_text(STATUS, &fill(text.update_size, &[("size", &size)]));
                self.found = Some((version, installer));
                // The focus stays on Cancel: a key pressed while waiting must not approve.
                ui.enable(IDOK, true);
            }
            Event::Ready(verified) => {
                self.result = Some(verified);
                return Some(true);
            }
            Event::Failed(failure) => {
                self.downloading = false;
                ui.set_text(STATUS, &failure_text(&failure));
                ui.show(PROGRESS, false);
                // A failed download can be tried again.
                ui.enable(IDOK, self.found.is_some());
            }
        }
        None
    }

    fn show_progress(&self, ui: &Controls) {
        let text = t();
        let size = self
            .found
            .as_ref()
            .map_or(1, |(_, installer)| installer.size);
        let received = self.received.load(Ordering::Relaxed);
        let status = if received >= size {
            text.update_checking.to_owned()
        } else {
            let values = [("done", &*megabytes(received)), ("size", &megabytes(size))];
            fill(text.update_progress, &values)
        };
        // Setting the same text again would make it flicker.
        if ui.text(STATUS) != status {
            ui.set_text(STATUS, &status);
        }
        let position = (received * STEPS / size) as usize;
        unsafe { SendMessageW(ui.item(PROGRESS), PBM_SETPOS, position, 0) };
    }
}

impl Form for Update<'_> {
    fn title(&self) -> String {
        t().update_title.to_owned()
    }

    fn size(&self) -> (i32, i32) {
        (WIDTH, 250)
    }

    fn create(&mut self, ui: &Controls) {
        let text = t();
        let inner = WIDTH - 32;
        let values = [("version", APP_VERSION), ("latest", "…")];
        ui.label(
            VERSIONS,
            &fill(text.update_versions_line, &values),
            (16, 16, inner, 36),
        );
        ui.label(EFFECTS, text.update_effects, (16, 60, inner, 54));
        ui.label(STATUS, text.update_looking, (16, 122, inner, 54));
        let bar = ui.add(PROGRESS_CLASSW, "", 0, 0, PROGRESS, (16, 180, inner, 14));
        unsafe { SendMessageW(bar, PBM_SETRANGE32, 0, STEPS as isize) };
        ui.show(PROGRESS, false);
        ui.button(PAGE, text.button_app_download, (16, 206, 130, 28), false);
        ui.button(
            IDOK,
            text.button_update_now,
            (WIDTH - 16 - 208, 206, 100, 28),
            false,
        );
        ui.button(
            IDCANCEL,
            text.button_cancel,
            (WIDTH - 16 - 100, 206, 100, 28),
            true,
        );
        ui.enable(IDOK, false);
        ui.focus(IDCANCEL);
        self.in_background("GPUtw update lookup", |events| {
            let _ = events.send(look());
        });
    }

    fn command(&mut self, _ui: &Controls, id: i32, code: u32) -> Option<bool> {
        if id == PAGE && code == BN_CLICKED {
            launch::open_url(DOWNLOAD_URL);
        }
        None
    }

    fn accept(&mut self, ui: &Controls) -> bool {
        // Enter can arrive while the button is disabled.
        let Some(found) = self.found.clone().filter(|_| ui.is_enabled(IDOK)) else {
            return false;
        };
        ui.enable(IDOK, false);
        ui.focus(IDCANCEL);
        self.received.store(0, Ordering::Relaxed);
        self.downloading = true;
        self.show_progress(ui);
        ui.show(PROGRESS, true);
        let folder: PathBuf = self.folder.to_owned();
        let cancel = Arc::clone(&self.cancel);
        let received = Arc::clone(&self.received);
        self.in_background("GPUtw update download", move |events| {
            fetch(
                update::source(),
                found,
                &folder,
                &cancel,
                &received,
                &events,
            );
        });
        false
    }

    fn cancel(&mut self, _ui: &Controls) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    fn interval(&self) -> Option<u32> {
        Some(TICK_MS)
    }

    fn tick(&mut self, ui: &Controls) -> Option<bool> {
        if let Ok(event) = self.events.try_recv() {
            return self.handle(ui, event);
        }
        if self.downloading {
            self.show_progress(ui);
        }
        None
    }
}

/// Returns the installer to start and its version, or `None` when the user cancelled.
pub fn show(owner: HWND, folder: &Path) -> Option<(Verified, Version)> {
    let (sender, events) = mpsc::channel();
    let mut dialog = Update {
        folder,
        sender,
        events,
        cancel: Arc::new(AtomicBool::new(false)),
        received: Arc::new(AtomicU64::new(0)),
        downloading: false,
        found: None,
        result: None,
    };
    if !run_modal(owner, &mut dialog) {
        // The download can finish in the moment the user cancels.
        for event in dialog.events.try_iter() {
            if let Event::Ready(verified) = event {
                verified.discard();
            }
        }
        return None;
    }
    let version = dialog.found.map(|(version, _)| version)?;
    Some((dialog.result?, version))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::update::Refusal;
    use std::io;

    #[test]
    fn sizes_are_shown_in_megabytes() {
        assert_eq!(megabytes(24_842_446), "23.7");
        assert_eq!(megabytes(0), "0.0");
    }

    #[test]
    fn failures_say_what_to_do() {
        let text = t();
        let network = failure_text(&Failure::Network(io::Error::other("HTTP 404")));
        assert_eq!(
            network,
            fill(text.update_failed_network, &[("error", "HTTP 404")])
        );
        for failure in [Failure::Mismatch, Failure::Refused(Refusal::Signature)] {
            let expected = fill(text.update_failed_check, &[("error", &failure.to_string())]);
            assert_eq!(failure_text(&failure), expected);
        }
    }
}
