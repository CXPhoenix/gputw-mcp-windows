//! Balloons of the notification area.

use super::{Notice, COPYDATA_ID};
use crate::launch;
use crate::tray::{dispatch_messages, icon_data, show_balloon, small_icon, STARTING_ICON};
use crate::win::{wide, window_is_ours};
use std::cell::Cell;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const NOTICE_MESSAGE: u32 = WM_APP + 1;

/// This group's tray icon.
#[derive(Clone)]
pub struct Outlet {
    window_class: String,
}

impl Outlet {
    pub fn new(window_class: String) -> Self {
        Self { window_class }
    }

    pub fn window_class(&self) -> &str {
        &self.window_class
    }

    /// Whether the tray icon took the notice.
    pub fn deliver(&self, notice: &Notice) -> bool {
        deliver(&self.window_class, notice)
    }

    /// Uses a temporary icon for up to `limit` when there is no tray icon.
    pub fn show(&self, notice: &Notice, limit: Duration) {
        if !self.deliver(notice) {
            show_alone(notice, limit);
        }
    }
}

/// Hands the notice to this group's tray window, which may belong to another session.
fn deliver(window_class: &str, notice: &Notice) -> bool {
    let class = wide(window_class);
    let window = unsafe { FindWindowW(class.as_ptr(), null()) };
    // Window classes are not securable: another account on this desktop could register
    // ours and collect key names and states.
    if window.is_null() || !window_is_ours(window) {
        return false;
    }
    let units = notice.encode();
    let copy = COPYDATASTRUCT {
        dwData: COPYDATA_ID,
        cbData: (units.len() * 2) as u32,
        lpData: units.as_ptr().cast_mut().cast(),
    };
    let mut result = 0;
    let sent = unsafe {
        SendMessageTimeoutW(
            window,
            WM_COPYDATA,
            0,
            (&raw const copy) as LPARAM,
            SMTO_ABORTIFHUNG,
            2_000,
            &mut result,
        )
    };
    sent != 0 && result != 0
}

thread_local! {
    static BALLOON_EVENT: Cell<u32> = const { Cell::new(0) };
}

/// Shows a notice with a temporary icon when no tray icon exists, for up to `limit`.
pub fn show_alone(notice: &Notice, limit: Duration) {
    let class = wide("GPUtwMcpNotice");
    let instance = unsafe { GetModuleHandleW(null()) };
    let window = unsafe {
        let definition = WNDCLASSW {
            lpfnWndProc: Some(notice_proc),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        RegisterClassW(&definition);
        CreateWindowExW(
            0,
            class.as_ptr(),
            class.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            instance,
            null(),
        )
    };
    if window.is_null() {
        return;
    }
    let icon = small_icon(instance, STARTING_ICON);
    let mut data = icon_data(window);
    data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    data.uCallbackMessage = NOTICE_MESSAGE;
    data.hIcon = icon;
    let tip = wide("GPUtw MCP");
    data.szTip[..tip.len()].copy_from_slice(&tip);
    unsafe {
        if Shell_NotifyIconW(NIM_ADD, &data) != 0 {
            BALLOON_EVENT.with(|event| event.set(0));
            if show_balloon(window, notice) {
                let deadline = Instant::now() + limit;
                loop {
                    let event = BALLOON_EVENT.with(Cell::get);
                    if event == NIN_BALLOONUSERCLICK {
                        launch::act(notice.action);
                        break;
                    }
                    if matches!(event, NIN_BALLOONTIMEOUT | NIN_BALLOONHIDE) {
                        break;
                    }
                    let left = deadline.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        break;
                    }
                    MsgWaitForMultipleObjects(
                        0,
                        null(),
                        0,
                        left.as_millis().max(1) as u32,
                        QS_ALLINPUT,
                    );
                    dispatch_messages();
                }
            }
            Shell_NotifyIconW(NIM_DELETE, &icon_data(window));
        }
        DestroyWindow(window);
        if !icon.is_null() {
            DestroyIcon(icon);
        }
    }
}

unsafe extern "system" fn notice_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == NOTICE_MESSAGE {
        BALLOON_EVENT.with(|event| event.set(lparam as u32 & 0xffff));
        return 0;
    }
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}
