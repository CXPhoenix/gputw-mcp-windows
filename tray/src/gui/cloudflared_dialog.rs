//! Asks before cloudflared is downloaded, then shows the progress.

use crate::gui::form::{run_modal, Controls, Form};
use crate::launch;
use crate::text::{fill, t};
use crate::update::download::Failure;
use crate::web::cloudflared::{self, Pin, LICENSE_URL};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::Controls::{PBM_SETPOS, PBM_SETRANGE32, PROGRESS_CLASSW};
use windows_sys::Win32::UI::WindowsAndMessaging::{SendMessageW, BN_CLICKED, IDCANCEL, IDOK};

const EXPLAIN: i32 = 420;
const STATUS: i32 = 421;
const PROGRESS: i32 = 422;
const LICENSE: i32 = 423;
const WIDTH: i32 = 460;
const TICK_MS: u32 = 100;
const STEPS: u64 = 1_000;

struct Download {
    pin: Pin,
    cancel: Arc<AtomicBool>,
    received: Arc<AtomicU64>,
    result: Option<Receiver<Result<(), Failure>>>,
}

fn megabytes(bytes: u64) -> String {
    format!("{:.1}", bytes as f64 / 1_048_576.0)
}

impl Download {
    fn failed(&mut self, ui: &Controls, error: &str) {
        self.result = None;
        ui.show(PROGRESS, false);
        ui.set_text(STATUS, &fill(t().cloudflared_failed, &[("error", error)]));
        ui.enable(IDOK, true);
    }
}

impl Form for Download {
    fn title(&self) -> String {
        t().cloudflared_title.to_owned()
    }

    fn size(&self) -> (i32, i32) {
        (WIDTH, 270)
    }

    fn create(&mut self, ui: &Controls) {
        let text = t();
        let inner = WIDTH - 32;
        let values = [
            ("version", &*self.pin.version.to_string()),
            ("size", &megabytes(self.pin.file.size)),
        ];
        let explain = fill(text.cloudflared_explain, &values);
        ui.label(EXPLAIN, &explain, (16, 16, inner, 118));
        ui.label(STATUS, "", (16, 140, inner, 54));
        let bar = ui.add(PROGRESS_CLASSW, "", 0, 0, PROGRESS, (16, 200, inner, 14));
        unsafe { SendMessageW(bar, PBM_SETRANGE32, 0, STEPS as isize) };
        ui.show(PROGRESS, false);
        ui.button(LICENSE, text.cloudflared_license, (16, 226, 120, 28), false);
        ui.button(
            IDOK,
            text.button_download,
            (WIDTH - 16 - 208, 226, 100, 28),
            false,
        );
        ui.button(
            IDCANCEL,
            text.button_cancel,
            (WIDTH - 16 - 100, 226, 100, 28),
            true,
        );
        ui.focus(IDCANCEL);
    }

    fn command(&mut self, _ui: &Controls, id: i32, code: u32) -> Option<bool> {
        if id == LICENSE && code == BN_CLICKED {
            launch::open_url(LICENSE_URL);
        }
        None
    }

    fn accept(&mut self, ui: &Controls) -> bool {
        // Enter can arrive while the button is disabled.
        if self.result.is_some() {
            return false;
        }
        ui.enable(IDOK, false);
        ui.focus(IDCANCEL);
        ui.show(PROGRESS, true);
        self.received.store(0, Ordering::Relaxed);
        let (sender, result) = mpsc::channel();
        let (cancel, received) = (Arc::clone(&self.cancel), Arc::clone(&self.received));
        let started = thread::Builder::new()
            .name("cloudflared download".into())
            .spawn(move || {
                let result = cloudflared::download(&cancel, &mut |bytes| {
                    received.store(bytes, Ordering::Relaxed);
                });
                let _ = sender.send(result.map(|_| ()));
            });
        self.result = Some(result);
        if let Err(error) = started {
            self.failed(ui, &error.to_string());
        }
        false
    }

    fn cancel(&mut self, _ui: &Controls) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    fn interval(&self) -> Option<u32> {
        Some(TICK_MS)
    }

    fn tick(&mut self, ui: &Controls) -> Option<bool> {
        let result = self.result.as_ref()?.try_recv();
        match result {
            Ok(Ok(())) => return Some(true),
            Ok(Err(failure)) => {
                self.failed(ui, &failure.to_string());
                return None;
            }
            Err(_) => {}
        }
        let received = self.received.load(Ordering::Relaxed);
        let size = self.pin.file.size;
        let values = [("done", &*megabytes(received)), ("size", &megabytes(size))];
        let status = fill(t().update_progress, &values);
        // Setting the same text again would make it flicker.
        if ui.text(STATUS) != status {
            ui.set_text(STATUS, &status);
        }
        let position = (received * STEPS / size) as usize;
        unsafe { SendMessageW(ui.item(PROGRESS), PBM_SETPOS, position, 0) };
        None
    }
}

/// Returns whether cloudflared is there now.
pub fn show(owner: HWND) -> bool {
    let Some(pin) = Pin::current() else {
        return false;
    };
    let mut dialog = Download {
        pin,
        cancel: Arc::new(AtomicBool::new(false)),
        received: Arc::new(AtomicU64::new(0)),
        result: None,
    };
    run_modal(owner, &mut dialog)
}
