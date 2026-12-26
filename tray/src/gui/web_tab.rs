//! The page for web access in the GPUtw MCP manager window.

use crate::data::DataDir;
use crate::gui::cloudflared_dialog;
use crate::gui::dialogs;
use crate::gui::form::{Controls, Rect};
use crate::gui::{busy, copy_secret};
use crate::keys::name::KeyName;
use crate::keys::vault::SystemVault;
use crate::lang::{self, ContentLang};
use crate::launch;
use crate::text::{fill, t};
use crate::web::control::{self, Running};
use crate::web::settings::{parse_hostname, parse_port, CustomImages, Mode, Protocol, Settings};
use crate::web::state::{self, service, status_text, Status};
use crate::web::{cloudflared, host, secrets, Ended};
use crate::win::message_box;
use std::io;
use std::path::Path;
use std::ptr::null;
use windows_sys::Win32::Graphics::Gdi::InvalidateRect;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CBN_SELCHANGE, EN_CHANGE, ES_NUMBER, ES_READONLY, MB_ICONWARNING,
};

const INTRO: i32 = 50;
const MODE_LABEL: i32 = 51;
const MODE: i32 = 52;
const HINT: i32 = 53;
const KEY_LABEL: i32 = 54;
const KEY: i32 = 55;
const HOSTNAME_LABEL: i32 = 56;
const HOSTNAME: i32 = 57;
const TOKEN_LABEL: i32 = 58;
const TOKEN_STATE: i32 = 59;
const TOKEN_SET: i32 = 60;
const TOKEN_CLEAR: i32 = 61;
const PROTOCOL_LABEL: i32 = 62;
const PROTOCOL: i32 = 63;
const PORT_LABEL: i32 = 64;
const PORT: i32 = 65;
const SAFETY: i32 = 66;
const START: i32 = 67;
const STOP: i32 = 68;
const COPY: i32 = 69;
const RENEW: i32 = 70;
const LOG: i32 = 71;
const GUIDE: i32 = 72;
const STATUS: i32 = 73;
const URL: i32 = 74;
const WARNING: i32 = 75;
const IMAGES_LABEL: i32 = 76;
const IMAGES: i32 = 77;
pub(crate) const CONTROLS: [i32; 28] = [
    INTRO,
    MODE_LABEL,
    MODE,
    HINT,
    KEY_LABEL,
    KEY,
    HOSTNAME_LABEL,
    HOSTNAME,
    TOKEN_LABEL,
    TOKEN_STATE,
    TOKEN_SET,
    TOKEN_CLEAR,
    PROTOCOL_LABEL,
    PROTOCOL,
    PORT_LABEL,
    PORT,
    IMAGES_LABEL,
    IMAGES,
    SAFETY,
    START,
    STOP,
    COPY,
    RENEW,
    LOG,
    GUIDE,
    STATUS,
    URL,
    WARNING,
];
const BUTTONS: [i32; 6] = [START, STOP, COPY, RENEW, LOG, GUIDE];
const WIDTH: i32 = super::skill_tab::WIDTH;
const FIELD: i32 = 140;
const HIDDEN: Rect = (0, 0, 0, 0);

fn guide_url(lang: ContentLang) -> &'static str {
    match lang {
        ContentLang::Chinese => {
            "https://cxphoenix.github.io/gputw-mcp-windows/zh-TW/guide/web-access"
        }
        ContentLang::Japanese => {
            "https://cxphoenix.github.io/gputw-mcp-windows/ja/guide/web-access"
        }
        ContentLang::English => "https://cxphoenix.github.io/gputw-mcp-windows/guide/web-access",
    }
}

pub(crate) struct WebTab {
    /// The keys behind the entries of the key list, after the one for the default key.
    keys: Vec<KeyName>,
    status: Option<Status>,
    /// What this window started and has not seen running yet, or not ended yet.
    running: Option<Running>,
    /// Why the last start ended.
    problem: Option<String>,
    /// The settings as last read or saved. What the page shows can be newer.
    saved: Option<Settings>,
}

impl WebTab {
    pub(crate) fn new() -> Self {
        Self {
            keys: Vec::new(),
            status: None,
            running: None,
            problem: None,
            saved: None,
        }
    }

    pub(crate) fn owns(id: i32) -> bool {
        CONTROLS.contains(&id)
    }

    /// Whether `id` is shown in the color for warnings.
    pub(crate) fn is_warning(&self, ui: &Controls, id: i32) -> bool {
        id == WARNING
            || (id == HINT && self.mode(ui) == Mode::Temporary)
            || (id == STATUS && self.problem.is_some() && self.status.is_none())
    }

    pub(crate) fn build(&self, ui: &Controls) {
        let text = t();
        ui.label(INTRO, text.web_intro, HIDDEN);
        ui.label(MODE_LABEL, text.web_mode_label, HIDDEN);
        let modes = Mode::ALL.map(|mode| {
            match mode {
                Mode::Temporary => text.web_mode_temporary,
                Mode::Fixed => text.web_mode_fixed,
                Mode::Local => text.web_mode_local,
            }
            .to_owned()
        });
        ui.combo(MODE, HIDDEN, &modes, 0);
        ui.label(HINT, "", HIDDEN);
        ui.label(KEY_LABEL, text.web_key_label, HIDDEN);
        ui.combo(KEY, HIDDEN, &[], 0);
        ui.label(HOSTNAME_LABEL, text.web_hostname_label, HIDDEN);
        ui.edit(HOSTNAME, "", HIDDEN, 0);
        ui.label(TOKEN_LABEL, text.web_token_label, HIDDEN);
        ui.label(TOKEN_STATE, "", HIDDEN);
        ui.button(TOKEN_SET, text.web_token_set, HIDDEN, false);
        ui.button(TOKEN_CLEAR, text.web_token_clear, HIDDEN, false);
        ui.label(PROTOCOL_LABEL, text.web_protocol_label, HIDDEN);
        let protocols = Protocol::ALL.map(|protocol| {
            match protocol {
                Protocol::Auto => text.web_protocol_auto,
                Protocol::Quic => text.web_protocol_quic,
                Protocol::Http2 => text.web_protocol_http2,
            }
            .to_owned()
        });
        ui.combo(PROTOCOL, HIDDEN, &protocols, 0);
        ui.label(PORT_LABEL, text.web_port_label, HIDDEN);
        ui.edit(PORT, "", HIDDEN, ES_NUMBER as u32);
        ui.label(IMAGES_LABEL, text.web_images_label, HIDDEN);
        let images = CustomImages::ALL.map(|choice| {
            match choice {
                CustomImages::Disabled => text.web_images_disabled,
                CustomImages::CreateOnly => text.web_images_create,
                CustomImages::CreateAndSwitch => text.web_images_switch,
            }
            .to_owned()
        });
        ui.combo(IMAGES, HIDDEN, &images, 0);
        ui.label(SAFETY, text.web_safety, HIDDEN);
        let labels = [
            text.button_web_start,
            text.button_web_stop,
            text.button_web_copy,
            text.button_web_renew,
            text.button_web_log,
            text.button_web_guide,
        ];
        for (id, label) in BUTTONS.into_iter().zip(labels) {
            ui.button(id, label, HIDDEN, false);
        }
        ui.label(STATUS, "", HIDDEN);
        ui.edit(URL, "", HIDDEN, ES_READONLY as u32);
        ui.label(WARNING, text.web_temporary_warning, HIDDEN);
    }

    pub(crate) fn show(&self, ui: &Controls, visible: bool) {
        for id in CONTROLS {
            ui.show(id, visible);
        }
        if visible {
            let mode = self.mode(ui);
            for id in [
                HOSTNAME_LABEL,
                HOSTNAME,
                TOKEN_LABEL,
                TOKEN_STATE,
                TOKEN_SET,
                TOKEN_CLEAR,
            ] {
                ui.show(id, mode == Mode::Fixed);
            }
            ui.show(PROTOCOL_LABEL, mode.needs_tunnel());
            ui.show(PROTOCOL, mode.needs_tunnel());
            ui.show(URL, self.has_url());
            ui.show(WARNING, self.is_temporary());
        }
    }

    /// Places the controls from `top` down and returns the bottom edge, at 96 DPI.
    pub(crate) fn layout(&self, ui: &Controls, top: i32) -> i32 {
        let inner = WIDTH - 32;
        let mode = self.mode(ui);
        let mut y = top;
        let field = |y: &mut i32, label: i32, control: i32, width: i32| {
            ui.place(label, (16, *y + 4, FIELD - 24, 20));
            ui.place(control, (FIELD, *y, width, 24));
            *y += 32;
        };
        // A combo box needs its height for the open list.
        let choice = |y: &mut i32, label: i32, control: i32| {
            ui.place(label, (16, *y + 4, FIELD - 24, 20));
            ui.place(control, (FIELD, *y, 470, 200));
            *y += 32;
        };
        ui.place(INTRO, (16, y, inner, 36));
        y += 44;
        choice(&mut y, MODE_LABEL, MODE);
        ui.place(HINT, (FIELD, y, WIDTH - 16 - FIELD, 54));
        y += 60;
        if mode == Mode::Fixed {
            field(&mut y, HOSTNAME_LABEL, HOSTNAME, 470);
            ui.place(TOKEN_LABEL, (16, y + 4, FIELD - 24, 20));
            ui.place(TOKEN_STATE, (FIELD, y + 4, 270, 20));
            ui.place(TOKEN_SET, (FIELD + 280, y - 2, 92, 28));
            ui.place(TOKEN_CLEAR, (FIELD + 378, y - 2, 92, 28));
            y += 34;
        }
        choice(&mut y, KEY_LABEL, KEY);
        if mode.needs_tunnel() {
            choice(&mut y, PROTOCOL_LABEL, PROTOCOL);
        }
        field(&mut y, PORT_LABEL, PORT, 90);
        choice(&mut y, IMAGES_LABEL, IMAGES);
        ui.place(SAFETY, (16, y + 4, inner, 54));
        y += 66;
        y = ui.button_row(&BUTTONS, (16, y), WIDTH - 16, 92) + 12;
        ui.place(STATUS, (16, y, inner, 36));
        y += 40;
        if self.has_url() {
            ui.place(URL, (16, y, inner, 24));
            y += 32;
        }
        if self.is_temporary() {
            ui.place(WARNING, (16, y, inner, 36));
            y += 42;
        }
        self.repaint(ui);
        y + 8
    }

    fn has_url(&self) -> bool {
        self.status
            .as_ref()
            .is_some_and(|status| status.origin.is_some())
    }

    fn is_temporary(&self) -> bool {
        self.status
            .as_ref()
            .is_some_and(|status| status.mode == Mode::Temporary && status.origin.is_some())
    }

    fn mode(&self, ui: &Controls) -> Mode {
        ui.selected(MODE)
            .and_then(|index| Mode::ALL.get(index).copied())
            .unwrap_or_default()
    }

    /// Shows the current state, and the first time the saved settings. Called when the page
    /// opens.
    pub(crate) fn reload(&mut self, ui: &Controls, dir: &DataDir, keys: &[KeyName]) {
        self.status = state::current();
        if self.status.is_some() {
            self.problem = None;
        }
        let settings = match Settings::load(dir) {
            Ok(settings) => settings,
            Err(error) => {
                warn(ui, &error.to_string());
                Settings::default()
            }
        };
        if self.status.is_none() && self.saved.as_ref() == Some(&settings) {
            // What was typed and not started yet stays.
            let chosen = self.chosen_key(ui);
            self.fill_keys(ui, keys, chosen.as_ref());
            self.show_token(ui);
            self.show_status(ui);
            return;
        }
        self.fill_keys(ui, keys, settings.key.as_ref());
        let position = |found: Option<usize>| found.unwrap_or(0);
        select(
            ui,
            MODE,
            position(Mode::ALL.iter().position(|mode| *mode == settings.mode)),
        );
        select(
            ui,
            PROTOCOL,
            position(
                Protocol::ALL
                    .iter()
                    .position(|protocol| *protocol == settings.protocol),
            ),
        );
        select(
            ui,
            IMAGES,
            position(
                CustomImages::ALL
                    .iter()
                    .position(|choice| *choice == settings.custom_images),
            ),
        );
        ui.set_text(HOSTNAME, settings.hostname.as_deref().unwrap_or_default());
        ui.set_text(PORT, &settings.port.to_string());
        self.saved = Some(settings);
        self.show_token(ui);
        self.show_hint(ui);
        self.show_status(ui);
    }

    /// A saved key that no longer exists stays in the list. Starting with it fails, where
    /// silently choosing another key could give an AI tool more permissions.
    fn fill_keys(&mut self, ui: &Controls, keys: &[KeyName], chosen: Option<&KeyName>) {
        self.keys = keys.to_vec();
        if let Some(name) = chosen.filter(|name| !keys.contains(name)) {
            self.keys.push(name.clone());
        }
        let mut items = vec![t().web_default_key.to_owned()];
        items.extend(self.keys.iter().map(|name| {
            if keys.contains(name) {
                name.to_string()
            } else {
                fill(t().web_missing_key, &[("name", name.as_str())])
            }
        }));
        let selected = chosen
            .and_then(|name| self.keys.iter().position(|key| key == name))
            .map_or(0, |index| index + 1);
        ui.set_items(KEY, &items, selected);
    }

    fn chosen_key(&self, ui: &Controls) -> Option<KeyName> {
        ui.selected(KEY)
            .and_then(|index| index.checked_sub(1))
            .and_then(|index| self.keys.get(index).cloned())
    }

    /// The colors of these texts depend on the state, which is in use while a text is set.
    /// Windows asks again when they are painted later.
    fn repaint(&self, ui: &Controls) {
        for id in [HINT, STATUS, WARNING] {
            unsafe { InvalidateRect(ui.item(id), null(), 1) };
        }
    }

    /// A key was renamed on the other page, and in the saved settings.
    pub(crate) fn rename_key(&mut self, old: &KeyName, new: &KeyName) {
        let saved = self.saved.as_mut().and_then(|saved| saved.key.as_mut());
        for name in self.keys.iter_mut().chain(saved) {
            if name == old {
                *name = new.clone();
            }
        }
    }

    fn show_token(&self, ui: &Controls) {
        let saved = SystemVault::web()
            .and_then(|vault| secrets::tunnel_token(&vault))
            .is_ok_and(|token| token.is_some());
        let text = if saved {
            t().web_token_saved
        } else {
            t().web_token_none
        };
        ui.set_text(TOKEN_STATE, text);
        ui.enable(TOKEN_CLEAR, saved && self.status.is_none());
    }

    fn show_hint(&self, ui: &Controls) {
        let text = t();
        let port = parse_port(&ui.text(PORT)).unwrap_or(crate::web::settings::DEFAULT_PORT);
        let hint = match self.mode(ui) {
            Mode::Temporary => text.web_hint_temporary.to_owned(),
            Mode::Fixed => fill(text.web_hint_fixed, &[("service", &service(port))]),
            Mode::Local => text.web_hint_local.to_owned(),
        };
        if ui.text(HINT) != hint {
            ui.set_text(HINT, &hint);
        }
        self.repaint(ui);
    }

    fn show_status(&self, ui: &Controls) {
        let text = match (&self.status, &self.problem, &self.running) {
            (None, Some(problem), _) => problem.clone(),
            (None, None, Some(_)) => t().web_status_starting.to_owned(),
            (status, _, _) => status_text(status.as_ref()),
        };
        ui.set_text(STATUS, &text);
        let url = self.status.as_ref().and_then(|status| {
            let secret = SystemVault::web()
                .and_then(|vault| secrets::existing_url_secret(&vault))
                .ok()??;
            status.masked_url(&secret)
        });
        ui.set_text(URL, &url.unwrap_or_default());
        let on = self.status.is_some() || self.running.is_some();
        for id in [
            MODE, KEY, HOSTNAME, PROTOCOL, PORT, IMAGES, TOKEN_SET, START,
        ] {
            ui.enable(id, !on);
        }
        ui.enable(
            TOKEN_CLEAR,
            !on && ui.text(TOKEN_STATE) == t().web_token_saved,
        );
        ui.enable(STOP, on);
        ui.enable(COPY, self.has_url());
        ui.enable(RENEW, self.has_url());
        self.repaint(ui);
    }

    /// Picks up changes of the process. Returns whether the page needs a new layout.
    pub(crate) fn refresh(&mut self, ui: &Controls) -> bool {
        if self.saved.is_none() {
            return false;
        }
        let status = state::current();
        let ended = self.running.as_ref().and_then(Running::ended);
        if let Some(ended) = ended {
            self.running = None;
            let settings = self.saved.clone().unwrap_or_default();
            self.problem = (ended != Ended::Stopped).then(|| ended.explain(&settings));
        }
        if status == self.status && ended.is_none() {
            return false;
        }
        self.status = status;
        if self.status.is_some() && ended.is_none() {
            self.problem = None;
        }
        self.show_status(ui);
        true
    }

    /// A choice or text was changed. Returns whether the page needs a new layout.
    pub(crate) fn changed(&mut self, ui: &Controls, id: i32, code: u32) -> bool {
        match (id, code) {
            (MODE, CBN_SELCHANGE) => {
                self.problem = None;
                self.show_hint(ui);
                self.show_status(ui);
                true
            }
            (PORT, EN_CHANGE) if self.saved.is_some() => {
                self.show_hint(ui);
                false
            }
            _ => false,
        }
    }

    pub(crate) fn command(&mut self, ui: &Controls, dir: &DataDir, launcher: &Path, id: i32) {
        let result = match id {
            START => self.start(ui, dir, launcher),
            STOP => self.stop(ui),
            COPY => self.copy(ui),
            RENEW => self.renew(ui),
            TOKEN_SET => self.set_token(ui),
            TOKEN_CLEAR => {
                let cleared = SystemVault::web()
                    .and_then(|vault| secrets::remove_tunnel_token(&vault).map(|_| ()));
                self.show_token(ui);
                cleared
            }
            LOG => {
                launch::open_url(&host::log_path(dir).display().to_string());
                Ok(())
            }
            GUIDE => {
                launch::open_url(guide_url(lang::content_lang()));
                Ok(())
            }
            _ => Ok(()),
        };
        if let Err(error) = result {
            warn(ui, &error.to_string());
        }
    }

    /// The settings on the page, or `None` after telling the user what is wrong.
    fn read(&self, ui: &Controls) -> Option<Settings> {
        let text = t();
        let Some(port) = parse_port(&ui.text(PORT)) else {
            warn(ui, text.web_port_invalid);
            ui.focus(PORT);
            return None;
        };
        let mode = self.mode(ui);
        let hostname = parse_hostname(&ui.text(HOSTNAME));
        if mode == Mode::Fixed && hostname.is_none() {
            warn(ui, text.web_hostname_invalid);
            ui.focus(HOSTNAME);
            return None;
        }
        Some(Settings {
            mode,
            port,
            key: self.chosen_key(ui),
            protocol: ui
                .selected(PROTOCOL)
                .and_then(|index| Protocol::ALL.get(index).copied())
                .unwrap_or_default(),
            hostname,
            custom_images: ui
                .selected(IMAGES)
                .and_then(|index| CustomImages::ALL.get(index).copied())
                .unwrap_or_default(),
        })
    }

    fn start(&mut self, ui: &Controls, dir: &DataDir, launcher: &Path) -> io::Result<()> {
        let Some(settings) = self.read(ui) else {
            return Ok(());
        };
        settings.save(dir)?;
        self.saved = Some(settings.clone());
        if let Some(hostname) = &settings.hostname {
            ui.set_text(HOSTNAME, hostname);
        }
        if settings.mode == Mode::Fixed {
            let vault = SystemVault::web()?;
            if secrets::tunnel_token(&vault)?.is_none() {
                self.set_token(ui)?;
                if secrets::tunnel_token(&vault)?.is_none() {
                    return Ok(());
                }
            }
        }
        let text = t();
        // Every time, because the address is another one every time.
        if settings.mode == Mode::Temporary
            && dialogs::ask(
                ui.window,
                text.web_temporary_title,
                text.web_temporary_question,
                &[text.button_cancel, text.button_web_start],
                0,
            ) != Some(1)
        {
            return Ok(());
        }
        if settings.mode.needs_tunnel()
            && !busy(ui.window, || cloudflared::installed().is_ok())
            && !cloudflared_dialog::show(ui.window)
        {
            return Ok(());
        }
        self.problem = None;
        self.running = Some(control::start(launcher)?);
        self.show_status(ui);
        Ok(())
    }

    fn stop(&mut self, ui: &Controls) -> io::Result<()> {
        if !busy(ui.window, control::stop)? {
            warn(ui, t().web_stop_failed);
        }
        self.problem = None;
        Ok(())
    }

    fn copy(&self, ui: &Controls) -> io::Result<()> {
        let secret = secrets::existing_url_secret(&SystemVault::web()?)?;
        let url = secret.and_then(|secret| self.status.as_ref()?.url(&secret));
        if url.is_some_and(|url| copy_secret(ui.window, &url)) {
            // The state stays readable: the URL may not work yet.
            let state = status_text(self.status.as_ref());
            ui.set_text(STATUS, &format!("{state} {}", t().web_copied));
        }
        Ok(())
    }

    fn renew(&self, ui: &Controls) -> io::Result<()> {
        let text = t();
        let buttons = [text.button_cancel, text.button_web_renew_confirm];
        let answer = dialogs::ask(
            ui.window,
            text.web_renew_title,
            text.web_renew_question,
            &buttons,
            0,
        );
        if answer == Some(1) {
            secrets::renew_url_secret(&SystemVault::web()?)?;
            control::announce_new_secret()?;
            self.show_status(ui);
        }
        Ok(())
    }

    fn set_token(&self, ui: &Controls) -> io::Result<()> {
        if let Some(token) = dialogs::prompt_tunnel_token(ui.window) {
            secrets::save_tunnel_token(&SystemVault::web()?, &token)?;
            // It was most likely pasted.
            crate::gui::clear_clipboard(ui.window);
        }
        self.show_token(ui);
        Ok(())
    }
}

fn warn(ui: &Controls, message: &str) {
    message_box(ui.window, t().manager_title, message, MB_ICONWARNING);
}

fn select(ui: &Controls, id: i32, index: usize) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SendMessageW, CB_SETCURSEL};
    unsafe { SendMessageW(ui.item(id), CB_SETCURSEL, index, 0) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::web::state::Phase;

    #[test]
    fn a_connected_tunnel_is_not_called_working_before_its_url_is() {
        let text = t();
        let status = |phase, mode| Status {
            phase,
            mode,
            port: 47_821,
            key: None,
            origin: Some("https://mcp.example.com".into()),
        };
        assert_eq!(status_text(None), text.web_status_off);
        let waiting = status_text(Some(&status(Phase::Checking, Mode::Fixed)));
        assert!(waiting.contains("http://127.0.0.1:47821"), "{waiting}");
        assert_eq!(
            status_text(Some(&status(Phase::Checking, Mode::Temporary))),
            text.web_status_checking_temporary
        );
        assert_eq!(
            status_text(Some(&status(Phase::Ready, Mode::Temporary))),
            text.web_status_ready
        );
    }
}
