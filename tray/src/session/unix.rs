//! The side of a connection that Linux and macOS share. There is no icon: notices go to
//! standard error.

use super::*;
use crate::unix::{event, process};

/// How often the worker is looked at when nothing else happens.
const POLL: Duration = Duration::from_secs(5);
/// The same once the worker has closed its output and is about to end.
const ENDING_POLL: Duration = Duration::from_millis(20);

pub(crate) use crate::unix::event::Event as Signal;

pub(crate) fn signal() -> io::Result<Signal> {
    Ok(Signal::default())
}

pub(crate) struct Group {
    pub(crate) outlet: Outlet,
}

impl Group {
    pub(crate) fn open() -> io::Result<Self> {
        instance::suffix()?;
        Ok(Self { outlet: Outlet })
    }

    /// Only the tray menu of Windows can stop every connection.
    pub(crate) fn is_closing(&self) -> io::Result<bool> {
        Ok(false)
    }
}

/// Ends a child process together with this one.
pub(crate) struct Lifeline {
    guard: Option<Child>,
}

impl Lifeline {
    pub(crate) fn new() -> io::Result<Self> {
        Ok(Self { guard: None })
    }

    pub(crate) fn prepare<'a>(&self, command: &'a mut Command) -> &'a mut Command {
        #[cfg(target_os = "linux")]
        process::end_with_parent(command);
        command
    }

    pub(crate) fn attach(&mut self, child: &Child) -> io::Result<()> {
        if cfg!(not(target_os = "linux")) {
            self.guard = Some(process::start_guard(child)?);
        }
        Ok(())
    }
}

impl Drop for Lifeline {
    fn drop(&mut self) {
        // Before its input ends: the process it watches is gone, and its number may be reused.
        if let Some(guard) = &mut self.guard {
            let _ = guard.kill();
            let _ = guard.wait();
        }
    }
}

/// Shows key notices for `worker` until it or its client ends.
pub(crate) fn watch_over(
    group: &Group,
    signals: &Signals,
    resolution: &Resolution,
    mut worker: Worker,
) -> io::Result<()> {
    let watch = match (&resolution.name, resolution.source) {
        (Some(name), KeySource::Flag | KeySource::Default) => KeyWatch::start(name.clone())
            .ok()
            .map(|watch| (name, watch)),
        _ => None,
    };
    let result = wait(group, signals, watch, &mut worker);
    worker.stop();
    result
}

fn wait(
    group: &Group,
    signals: &Signals,
    mut watch: Option<(&KeyName, KeyWatch)>,
    worker: &mut Worker,
) -> io::Result<()> {
    let handshake_deadline = Instant::now() + HANDSHAKE_TIMEOUT;
    let mut close_deadline = None;
    loop {
        let now = Instant::now();
        if close_deadline.is_none() && signals.client_closed.happened() {
            close_deadline = Some(now + CLIENT_CLOSE_GRACE);
        }
        if let Some(status) = worker.process.try_wait()? {
            event::wait(Duration::from_secs(2), || signals.output_done.happened());
            if signals.client_closed.happened() {
                return Ok(());
            }
            return Err(io::Error::other(format!(
                "Official MCP exited unexpectedly ({status})"
            )));
        }
        let ready = signals.ready.happened();
        let deadline = close_deadline.or_else(|| (!ready).then_some(handshake_deadline));
        if deadline.is_some_and(|time| now >= time) {
            return if close_deadline.is_some() {
                Ok(())
            } else {
                Err(io::Error::other(
                    "Official MCP did not complete initialization within 25 seconds",
                ))
            };
        }
        if watch
            .as_ref()
            .is_some_and(|(_, watch)| watch.done.happened())
        {
            if let Some((name, watch)) = watch.take() {
                show_result(group, name, &watch);
            }
        }

        let ending = signals.output_done.happened();
        let limit = if ending { ENDING_POLL } else { POLL };
        let limit = deadline.map_or(limit, |time| limit.min(time.saturating_duration_since(now)));
        event::wait(limit, || {
            (close_deadline.is_none() && signals.client_closed.happened())
                || (!ready && signals.ready.happened())
                || (!ending && signals.output_done.happened())
                || watch
                    .as_ref()
                    .is_some_and(|(_, watch)| watch.done.happened())
        });
    }
}

fn show_result(group: &Group, name: &KeyName, watch: &KeyWatch) {
    let Ok(Some(check)) = watch.result.try_recv() else {
        return;
    };
    match plan_notice(name, check, |stage| claim_reminder(name, stage)) {
        NoticePlan::Show { notice, .. } => group.outlet.show(&notice, REFUSAL_NOTICE_TIME),
        NoticePlan::Release(stage) => release_reminder(name, stage),
        NoticePlan::Nothing => {}
    }
}
