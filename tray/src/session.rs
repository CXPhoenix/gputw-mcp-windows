use crate::clock::SystemClock;
use crate::connections;
use crate::data::DataDir;
use crate::instance;
use crate::keys::legacy::UserEnvironment;
use crate::keys::manager::{KeyManager, SessionCheck};
use crate::keys::name::KeyName;
use crate::keys::probe::GpuTwProber;
use crate::keys::resolve::{self, KeySource, Resolution, ResolveError};
use crate::keys::secret::Secret;
use crate::keys::status::KeyState;
use crate::keys::store::{KeyFile, Reminder};
use crate::keys::vault::{self, SystemVault};
use crate::notice::{Notice, NoticeAction, Outlet};
use crate::package;
use crate::text::{fill, t};
use serde_json::Value;
use std::ffi::OsString;
use std::io::{self, BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

#[cfg(windows)]
#[path = "session/windows.rs"]
mod system;
#[cfg(unix)]
#[path = "session/unix.rs"]
mod system;

pub(crate) use system::{watch_over, Group, Lifeline, Signal};

const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(25);
const CLIENT_CLOSE_GRACE: Duration = Duration::from_secs(2);
const UNSAFE_NODE_VARIABLES: [&str; 4] = [
    "NODE_OPTIONS",
    "NODE_PATH",
    "NODE_COMPILE_CACHE",
    "NODE_TLS_REJECT_UNAUTHORIZED",
];
/// How long a refused connection keeps its own icon up to show why.
pub(crate) const REFUSAL_NOTICE_TIME: Duration = Duration::from_secs(6);

pub(crate) struct Signals {
    pub(crate) ready: Signal,
    pub(crate) client_closed: Signal,
    pub(crate) output_done: Signal,
}

impl Signals {
    pub(crate) fn new() -> io::Result<Self> {
        Ok(Self {
            ready: system::signal()?,
            client_closed: system::signal()?,
            output_done: system::signal()?,
        })
    }
}

/// A child process that never outlives this one.
pub(crate) struct Worker {
    pub(crate) process: Child,
    lifeline: Lifeline,
}

impl Worker {
    pub(crate) fn spawn(command: &mut Command) -> io::Result<Self> {
        let lifeline = Lifeline::new()?;
        let mut worker = Self {
            process: lifeline.prepare(command).spawn()?,
            lifeline,
        };
        worker.lifeline.attach(&worker.process)?;
        Ok(worker)
    }

    /// Starts the official MCP server with its input and output still unconnected.
    pub(crate) fn official(
        key: Option<&Secret>,
        without: impl IntoIterator<Item = OsString>,
    ) -> io::Result<(Self, ChildStdin, ChildStdout)> {
        let bundle = package::beside_program("runtime")?;
        let node = bundle.join(package::program("node"));
        let entry = bundle.join("stdio.mjs");
        if !(node.is_file() && entry.is_file()) {
            return Err(io::Error::other(format!(
                "Packaged runtime/{} or runtime/stdio.mjs is missing",
                package::program("node")
            )));
        }
        let mut command = Command::new(node);
        command
            .arg(entry)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        apply_worker_env(&mut command, key);
        for name in without {
            command.env_remove(name);
        }
        let mut worker = Self::spawn(&mut command)?;
        let input = worker.process.stdin.take().expect("piped stdin");
        let output = worker.process.stdout.take().expect("piped stdout");
        Ok((worker, input, output))
    }

    fn start(signals: &Arc<Signals>, key: Option<&Secret>) -> io::Result<Self> {
        let (worker, mut input, output) = Self::official(key, [])?;
        let input_signals = Arc::clone(signals);
        thread::Builder::new()
            .name("MCP input".into())
            .spawn(move || {
                let _ = io::copy(&mut io::stdin().lock(), &mut input);
                input_signals.client_closed.signal();
                drop(input);
            })?;
        let output_signals = Arc::clone(signals);
        thread::Builder::new()
            .name("MCP output".into())
            .spawn(move || {
                if forward_output(BufReader::new(output), io::stdout().lock(), &output_signals)
                    .is_err()
                {
                    output_signals.client_closed.signal();
                }
                output_signals.output_done.signal();
            })?;
        Ok(worker)
    }

    pub(crate) fn stop(&mut self) {
        if !matches!(self.process.try_wait(), Ok(Some(_))) {
            let _ = self.process.kill();
            let _ = self.process.wait();
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.stop();
    }
}

/// The worker holds the API key. The Node variables would let the caller's environment load
/// other code into it or turn off TLS certificate checks, and the resolved key always
/// replaces whatever the worker would inherit (or removes it when there is none).
fn apply_worker_env(command: &mut Command, key: Option<&Secret>) {
    for name in UNSAFE_NODE_VARIABLES {
        command.env_remove(name);
    }
    match key {
        Some(secret) => {
            command.env(resolve::VARIABLE, secret.expose());
        }
        None => {
            command.env_remove(resolve::VARIABLE);
        }
    }
}

fn forward_output(
    mut source: impl BufRead,
    mut output: impl Write,
    signals: &Signals,
) -> io::Result<()> {
    let mut line = Vec::new();
    let mut ready = false;
    while source.read_until(b'\n', &mut line)? > 0 {
        output.write_all(&line)?;
        output.flush()?;
        if !ready && is_initialize_response(&line) {
            ready = true;
            signals.ready.signal();
        }
        line.clear();
    }
    Ok(())
}

fn is_initialize_response(line: &[u8]) -> bool {
    let Ok(message) = serde_json::from_slice::<Value>(line) else {
        return false;
    };
    let result = &message["result"];
    result["protocolVersion"].is_string()
        && result["serverInfo"].is_object()
        && result["capabilities"].is_object()
}

/// The grayed tray menu line for this connection's key.
pub fn key_line(source: KeySource, name: Option<&KeyName>, state: Option<KeyState>) -> String {
    let text = t();
    match (source, name) {
        (KeySource::Flag | KeySource::Default, Some(name)) => {
            match state.filter(|state| state.needs_attention()) {
                Some(state) => fill(
                    text.tray_key_named_state,
                    &[("name", name.as_str()), ("state", &state.label(text))],
                ),
                None => fill(text.tray_key_named, &[("name", name.as_str())]),
            }
        }
        (KeySource::ClientEnv, _) => text.tray_key_client_env.to_owned(),
        (KeySource::Registry, _) => text.tray_key_registry.to_owned(),
        _ => text.tray_key_none.to_owned(),
    }
}

/// The reminder `key_notice` would show for this check. A rejected or expired key gets its
/// own notice, so its due reminder is neither claimed nor recorded as shown.
fn notice_reminder(check: &SessionCheck) -> Option<Reminder> {
    match (check.state, check.reminder) {
        (KeyState::Rejected | KeyState::Expired, _) => None,
        (_, Some(Reminder::Today)) => Some(Reminder::Today),
        (KeyState::Expiring(_), Some(stage)) => Some(stage),
        _ => None,
    }
}

/// The notice for a named key that GPUtw rejected, that is past its expiry date, or whose
/// expiry reminder is due.
pub fn key_notice(name: &KeyName, check: &SessionCheck) -> Option<Notice> {
    let text = t();
    let (title, body) = match (check.state, check.reminder) {
        (KeyState::Rejected, _) => (
            text.notice_key_rejected_title,
            text.notice_key_rejected_body,
        ),
        (KeyState::Expired, _) => (text.notice_key_expired_title, text.notice_key_expired_body),
        (_, Some(Reminder::Today)) => (text.notice_key_today_title, text.notice_key_today_body),
        (KeyState::Expiring(_), Some(_)) => (
            text.notice_key_expiring_title,
            text.notice_key_expiring_body,
        ),
        _ => return None,
    };
    let date = check
        .expires
        .map(|date| date.to_string())
        .unwrap_or_default();
    let days = check.state.days_left().unwrap_or(0).to_string();
    let values = [
        ("name", name.as_str()),
        ("date", date.as_str()),
        ("days", days.as_str()),
    ];
    Some(Notice {
        title: fill(title, &values),
        body: fill(body, &values),
        action: NoticeAction::Manager,
        warning: true,
    })
}

pub fn refusal_notice(error: &ResolveError) -> Notice {
    let text = t();
    let (name, title, body) = match error {
        ResolveError::Missing(name) => (
            name,
            text.notice_key_missing_title,
            text.notice_key_missing_body,
        ),
        ResolveError::Unreadable(name, error) if vault::is_unavailable(error) => {
            (name, text.notice_vault_title, text.notice_vault_body)
        }
        ResolveError::Unreadable(name, _) => (
            name,
            text.notice_vault_title,
            text.notice_key_unreadable_body,
        ),
    };
    let values = [("name", name.as_str())];
    Notice {
        title: fill(title, &values),
        body: fill(body, &values),
        action: NoticeAction::Manager,
        warning: true,
    }
}

pub(crate) fn resolve_key(flag: Option<&KeyName>) -> Result<Resolution, ResolveError> {
    let vault = SystemVault::for_instance(instance::current().ok().flatten().as_deref());
    let default = DataDir::user()
        .ok()
        .and_then(|dir| KeyFile::load(&dir).default);
    resolve::resolve(
        flag,
        resolve::client_env(),
        default.as_ref(),
        &vault,
        &UserEnvironment,
    )
}

/// Checks the connection's named key in the background so the worker starts at once.
struct KeyWatch {
    done: Arc<Signal>,
    result: Receiver<Option<SessionCheck>>,
}

impl KeyWatch {
    fn start(name: KeyName) -> io::Result<Self> {
        let done = Arc::new(system::signal()?);
        let signal = Arc::clone(&done);
        let (sender, result) = mpsc::channel();
        thread::Builder::new()
            .name("GPUtw key check".into())
            .spawn(move || {
                let _ = sender.send(check_session_key(&name));
                signal.signal();
            })?;
        Ok(Self { done, result })
    }
}

fn with_manager<T>(use_manager: impl FnOnce(&KeyManager<'_>) -> Option<T>) -> Option<T> {
    let vault = SystemVault::current().ok()?;
    let dir = DataDir::user().ok()?;
    let manager = KeyManager {
        vault: &vault,
        prober: &GpuTwProber,
        clock: &SystemClock,
        dir: &dir,
    };
    use_manager(&manager)
}

fn check_session_key(name: &KeyName) -> Option<SessionCheck> {
    with_manager(|manager| manager.session_check(name).ok())
}

/// Records the reminder for this connection. `false` when another connection already did,
/// or when `keys.json` cannot be updated.
fn claim_reminder(name: &KeyName, stage: Reminder) -> bool {
    with_manager(|manager| manager.claim_reminder(name, stage).ok()).unwrap_or(false)
}

/// Undoes `claim_reminder` for a notice that was never shown, so the next connection retries.
fn release_reminder(name: &KeyName, stage: Reminder) {
    let _ = with_manager(|manager| manager.release_reminder(name, stage).ok());
}

/// What a connection does with its finished key check.
#[derive(Debug, PartialEq, Eq)]
enum NoticePlan {
    Nothing,
    /// Hand the notice to the tray. `reminder` is the stage this connection claimed for it.
    Show {
        notice: Notice,
        reminder: Option<Reminder>,
    },
    /// The reminder was claimed but there is nothing to show, so it goes back.
    Release(Reminder),
}

/// Connections that start together all see the same due reminder; only the one whose `claim`
/// succeeds shows it. A rejected or expired key shows its own notice and claims nothing.
fn plan_notice(
    name: &KeyName,
    check: SessionCheck,
    claim: impl FnOnce(Reminder) -> bool,
) -> NoticePlan {
    plan_notice_with(check, claim, |check| key_notice(name, check))
}

fn plan_notice_with(
    mut check: SessionCheck,
    claim: impl FnOnce(Reminder) -> bool,
    notice: impl FnOnce(&SessionCheck) -> Option<Notice>,
) -> NoticePlan {
    check.reminder = notice_reminder(&check).filter(|&stage| claim(stage));
    match (notice(&check), check.reminder) {
        (Some(notice), reminder) => NoticePlan::Show { notice, reminder },
        (None, Some(stage)) => NoticePlan::Release(stage),
        (None, None) => NoticePlan::Nothing,
    }
}

pub fn run(key: Option<KeyName>) -> io::Result<()> {
    let group = Group::open()?;
    if group.is_closing()? {
        return Err(io::Error::other(
            "GPUtw MCP is shutting down. Reconnect from the MCP client.",
        ));
    }
    let mut resolution = match resolve_key(key.as_ref()) {
        Ok(resolution) => resolution,
        Err(error) => {
            // Elsewhere the error itself already reaches the log of the MCP client.
            if cfg!(windows) {
                group
                    .outlet
                    .show(&refusal_notice(&error), REFUSAL_NOTICE_TIME);
            }
            return Err(io::Error::other(error.to_string()));
        }
    };
    // The tray menu of Windows shows which key is in use.
    if let (true, Some(problem)) = (cfg!(unix), &resolution.skipped) {
        let notice = Notice {
            body: t().notice_default_key_skipped.to_owned(),
            ..refusal_notice(problem)
        };
        group.outlet.show(&notice, REFUSAL_NOTICE_TIME);
    }
    let _registration = connections::register(resolution.name.as_ref(), resolution.source).ok();
    let signals = Arc::new(Signals::new()?);
    let worker = Worker::start(&signals, resolution.secret.as_ref())?;
    drop(resolution.secret.take());
    watch_over(&group, &signals, &resolution, worker)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::Date;
    use crate::keys::probe::Probe;

    pub(super) fn name(text: &str) -> KeyName {
        KeyName::parse(text).unwrap()
    }

    pub(super) fn check(state: KeyState, reminder: Option<Reminder>) -> SessionCheck {
        SessionCheck {
            state,
            reminder,
            probed: Some(Probe::Valid),
            expires: Date::parse("2026-12-11"),
        }
    }

    #[test]
    fn only_initialization_result_marks_the_connection_ready() {
        assert!(is_initialize_response(
            br#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2025-06-18","serverInfo":{"name":"gputw"},"capabilities":{"tools":{}}}}"#
        ));
        assert!(!is_initialize_response(
            br#"{"id":1,"error":{"message":"unsupported"}}"#
        ));
        assert!(!is_initialize_response(
            br#"{"id":2,"result":{"tools":[]}}"#
        ));
        assert!(!is_initialize_response(b"invalid"));
    }

    #[test]
    fn key_lines_name_the_key_and_flag_problems() {
        let text = t();
        let school = name("school");
        assert_eq!(
            key_line(KeySource::Flag, Some(&school), None),
            fill(text.tray_key_named, &[("name", "school")])
        );
        assert_eq!(
            key_line(KeySource::Default, Some(&school), Some(KeyState::Valid)),
            fill(text.tray_key_named, &[("name", "school")])
        );
        assert_eq!(
            key_line(KeySource::Flag, Some(&school), Some(KeyState::Rejected)),
            fill(
                text.tray_key_named_state,
                &[
                    ("name", "school"),
                    ("state", &KeyState::Rejected.label(text))
                ]
            )
        );
        assert_eq!(
            key_line(KeySource::ClientEnv, None, None),
            text.tray_key_client_env
        );
        assert_eq!(
            key_line(KeySource::Registry, None, None),
            text.tray_key_registry
        );
        assert_eq!(key_line(KeySource::Unset, None, None), text.tray_key_none);
    }

    #[test]
    fn notices_cover_rejection_expiry_and_reminders() {
        let text = t();
        let school = name("school");
        let rejected = key_notice(&school, &check(KeyState::Rejected, None)).unwrap();
        assert_eq!(
            rejected.title,
            fill(text.notice_key_rejected_title, &[("name", "school")])
        );
        assert_eq!(rejected.action, NoticeAction::Manager);
        let expired = key_notice(&school, &check(KeyState::Expired, None)).unwrap();
        assert_eq!(
            expired.title,
            fill(text.notice_key_expired_title, &[("name", "school")])
        );
        let soon = key_notice(
            &school,
            &check(KeyState::Expiring(3), Some(Reminder::Days3)),
        )
        .unwrap();
        assert_eq!(
            soon.body,
            fill(
                text.notice_key_expiring_body,
                &[("date", "2026-12-11"), ("days", "3")]
            )
        );
        let today = key_notice(
            &school,
            &check(KeyState::Expiring(0), Some(Reminder::Today)),
        )
        .unwrap();
        assert_eq!(
            today.title,
            fill(text.notice_key_today_title, &[("name", "school")])
        );
        assert_eq!(
            key_notice(&school, &check(KeyState::Expiring(3), None)),
            None
        );
        assert_eq!(key_notice(&school, &check(KeyState::Valid, None)), None);
    }

    #[test]
    fn worker_environment_always_carries_the_resolved_key() {
        fn key_env(command: &Command) -> Option<Option<String>> {
            command
                .get_envs()
                .find(|(name, _)| *name == resolve::VARIABLE)
                .map(|(_, value)| value.map(|value| value.to_string_lossy().into_owned()))
        }
        let secret = Secret::from_input("gputw_live_flag1111").unwrap();
        let mut command = Command::new("node.exe");
        command.env(resolve::VARIABLE, "gputw_live_inherited9999");
        apply_worker_env(&mut command, Some(&secret));
        assert_eq!(
            key_env(&command),
            Some(Some("gputw_live_flag1111".to_owned()))
        );
        let mut command = Command::new("node.exe");
        apply_worker_env(&mut command, None);
        assert_eq!(key_env(&command), Some(None));
        assert!(command
            .get_envs()
            .any(|(name, value)| name == "NODE_OPTIONS" && value.is_none()));
    }

    #[test]
    fn refusals_explain_the_fix() {
        let text = t();
        let missing = refusal_notice(&ResolveError::Missing(name("school")));
        assert_eq!(
            missing.body,
            fill(text.notice_key_missing_body, &[("name", "school")])
        );
        let unreadable = refusal_notice(&ResolveError::Unreadable(
            name("school"),
            vault::unavailable(),
        ));
        assert_eq!(
            unreadable.title,
            fill(text.notice_vault_title, &[("name", "school")])
        );
        assert_eq!(unreadable.body, text.notice_vault_body);
        let damaged = refusal_notice(&ResolveError::Unreadable(
            name("school"),
            io::Error::other("stored key is not valid UTF-16"),
        ));
        assert_eq!(
            damaged.title,
            fill(text.notice_vault_title, &[("name", "school")])
        );
        assert_eq!(
            damaged.body,
            fill(text.notice_key_unreadable_body, &[("name", "school")])
        );
    }

    #[test]
    fn only_reminder_notices_claim_the_reminder() {
        assert_eq!(
            notice_reminder(&check(KeyState::Rejected, Some(Reminder::Days3))),
            None
        );
        assert_eq!(
            notice_reminder(&check(KeyState::Expired, Some(Reminder::Today))),
            None
        );
        assert_eq!(
            notice_reminder(&check(KeyState::Expiring(3), Some(Reminder::Days3))),
            Some(Reminder::Days3)
        );
        assert_eq!(
            notice_reminder(&check(KeyState::Expiring(0), Some(Reminder::Today))),
            Some(Reminder::Today)
        );
        assert_eq!(
            notice_reminder(&check(KeyState::Valid, Some(Reminder::Days14))),
            None
        );
        assert_eq!(notice_reminder(&check(KeyState::Expiring(3), None)), None);
    }

    #[test]
    fn a_claimed_reminder_is_shown_and_kept() {
        let mut claimed = None;
        let plan = plan_notice(
            &name("school"),
            check(KeyState::Expiring(3), Some(Reminder::Days3)),
            |stage| {
                claimed = Some(stage);
                true
            },
        );
        assert_eq!(claimed, Some(Reminder::Days3));
        let NoticePlan::Show { notice, reminder } = plan else {
            panic!("expected a notice, got {plan:?}");
        };
        assert_eq!(reminder, Some(Reminder::Days3));
        assert_eq!(
            Some(notice),
            key_notice(
                &name("school"),
                &check(KeyState::Expiring(3), Some(Reminder::Days3))
            )
        );
    }

    #[test]
    fn a_reminder_another_connection_claimed_is_not_shown() {
        let plan = plan_notice(
            &name("school"),
            check(KeyState::Expiring(3), Some(Reminder::Days3)),
            |_| false,
        );
        assert_eq!(plan, NoticePlan::Nothing);
    }

    #[test]
    fn a_claimed_reminder_without_a_notice_is_released() {
        let plan = plan_notice_with(
            check(KeyState::Expiring(3), Some(Reminder::Days3)),
            |_| true,
            |_| None,
        );
        assert_eq!(plan, NoticePlan::Release(Reminder::Days3));
    }

    #[test]
    fn a_rejected_key_claims_nothing_and_shows_its_own_notice() {
        let plan = plan_notice(
            &name("school"),
            check(KeyState::Rejected, Some(Reminder::Days3)),
            |_| panic!("a rejected key must not claim its reminder"),
        );
        let NoticePlan::Show { notice, reminder } = plan else {
            panic!("expected a notice, got {plan:?}");
        };
        assert_eq!(reminder, None);
        assert_eq!(
            Some(notice),
            key_notice(&name("school"), &check(KeyState::Rejected, None))
        );
    }

    #[test]
    fn a_valid_key_without_a_due_reminder_shows_nothing() {
        let plan = plan_notice(&name("school"), check(KeyState::Valid, None), |_| {
            panic!("nothing to claim")
        });
        assert_eq!(plan, NoticePlan::Nothing);
    }
}
