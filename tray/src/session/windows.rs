//! The Windows side of a connection: named kernel objects shared by the group, a job for
//! child processes, and the loop that also runs the tray icon.

use super::*;
use crate::notice;
use crate::tray::{self, Tray};
use crate::win::{event, shared, wide, Handle};
use std::mem::size_of_val;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::ptr::null;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::JobObjects::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// How long a key notice waits for this group's tray icon to appear.
const NOTICE_DELIVERY_WINDOW: Duration = Duration::from_secs(30);

pub(crate) use crate::win::Handle as Signal;

pub(crate) fn signal() -> io::Result<Signal> {
    event(None)
}

pub(crate) struct Group {
    pub(crate) quit: Handle,
    owner: Handle,
    pub(crate) outlet: Outlet,
}

impl Group {
    pub(crate) fn open() -> io::Result<Self> {
        let suffix = instance::suffix()?;
        let quit = shared(event(Some(&wide(&format!(
            "Local\\GPUtwMcp.Closing{suffix}"
        ))))?)?;
        let owner = shared(Handle::new(unsafe {
            CreateMutexW(
                null(),
                0,
                wide(&format!("Local\\GPUtwMcp.Tray{suffix}")).as_ptr(),
            )
        })?)?;
        Ok(Self {
            quit,
            owner,
            outlet: Outlet::new(format!("GPUtwMcpTrayWindow{suffix}")),
        })
    }

    /// Whether the user has stopped every connection of the group.
    pub(crate) fn is_closing(&self) -> io::Result<bool> {
        self.quit.is_set()
    }
}

/// A job whose processes end when its handle closes, however this process ends.
fn kill_on_close_job() -> io::Result<Handle> {
    let job = Handle::new(unsafe { CreateJobObjectW(null(), null()) })?;
    let limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION {
        BasicLimitInformation: JOBOBJECT_BASIC_LIMIT_INFORMATION {
            LimitFlags: JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
            ..Default::default()
        },
        ..Default::default()
    };
    if unsafe {
        SetInformationJobObject(
            job.raw(),
            JobObjectExtendedLimitInformation,
            (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
            size_of_val(&limits) as u32,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(job)
}

/// Ends a child process together with this one.
pub(crate) struct Lifeline(Handle);

impl Lifeline {
    pub(crate) fn new() -> io::Result<Self> {
        kill_on_close_job().map(Self)
    }

    pub(crate) fn prepare<'a>(&self, command: &'a mut Command) -> &'a mut Command {
        command.creation_flags(CREATE_NO_WINDOW)
    }

    pub(crate) fn attach(&mut self, child: &Child) -> io::Result<()> {
        if unsafe { AssignProcessToJobObject(self.0.raw(), raw(child)) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

fn raw(child: &Child) -> HANDLE {
    child.as_raw_handle() as HANDLE
}

/// A key notice waiting for this group's tray icon.
struct PendingNotice {
    notice: Notice,
    deadline: Instant,
    /// The reminder this notice claimed; released if the notice is never shown.
    reminder: Option<(KeyName, Reminder)>,
}

/// Key notices that left the queue without reaching the tray.
#[derive(Debug, Default, PartialEq, Eq)]
struct Leftovers {
    /// Notices to show with a temporary icon of their own.
    alone: Vec<Notice>,
    /// Claimed reminders to release so a later connection shows them.
    release: Vec<(KeyName, Reminder)>,
}

impl Leftovers {
    fn take(&mut self, pending: PendingNotice, show_alone: bool) {
        match pending.reminder {
            Some(reminder) => self.release.push(reminder),
            None if show_alone => self.alone.push(pending.notice),
            None => {}
        }
    }
}

/// Offers each waiting notice to the tray through `deliver` and drops those it took. Past
/// the delivery window, a notice stops waiting: a claimed reminder is released for a later
/// connection, and any other notice (a rejected or expired key) would be lost, so it gets a
/// temporary icon of its own.
fn sweep_notices(
    notices: &mut Vec<PendingNotice>,
    now: Instant,
    mut deliver: impl FnMut(&Notice) -> bool,
) -> Leftovers {
    let mut leftovers = Leftovers::default();
    let mut waiting = Vec::new();
    for pending in notices.drain(..) {
        if now >= pending.deadline {
            leftovers.take(pending, true);
        } else if !deliver(&pending.notice) {
            waiting.push(pending);
        }
    }
    *notices = waiting;
    leftovers
}

/// The notices still waiting when the connection ends. A process that owned the tray has
/// already lost its icon, so it does not show them again on a temporary one.
fn abandon_notices(notices: Vec<PendingNotice>, owned_tray: bool) -> Leftovers {
    let mut leftovers = Leftovers::default();
    for pending in notices {
        leftovers.take(pending, !owned_tray);
    }
    leftovers
}

/// Shows the notice with its own temporary icon without holding up the MCP relay.
fn show_alone_in_background(notice: Notice) {
    let _ = thread::Builder::new()
        .name("GPUtw key notice".into())
        .spawn(move || notice::show_alone(&notice, REFUSAL_NOTICE_TIME));
}

/// Shows the tray icon and key notices for `worker` until it, its client or the group ends.
pub(crate) fn watch_over(
    group: &Group,
    signals: &Signals,
    resolution: &Resolution,
    mut worker: Worker,
) -> io::Result<()> {
    let watch = match (&resolution.name, resolution.source) {
        (Some(name), KeySource::Flag | KeySource::Default) => KeyWatch::start(name.clone()).ok(),
        _ => None,
    };
    let mut monitor = Monitor {
        group,
        signals,
        tray: None,
        owns_tray: false,
        source: resolution.source,
        name: resolution.name.clone(),
        key_line: key_line(resolution.source, resolution.name.as_ref(), None),
        watch,
        notices: Vec::new(),
    };
    let result = monitor.wait(&mut worker);
    worker.stop();
    result
}

struct Monitor<'a> {
    group: &'a Group,
    signals: &'a Signals,
    tray: Option<Tray>,
    owns_tray: bool,
    source: KeySource,
    name: Option<KeyName>,
    key_line: String,
    watch: Option<KeyWatch>,
    notices: Vec<PendingNotice>,
}

impl Monitor<'_> {
    fn wait(&mut self, worker: &mut Worker) -> io::Result<()> {
        let handshake_deadline = Instant::now() + HANDSHAKE_TIMEOUT;
        let mut close_deadline = None;
        let mut tray_warning = false;
        loop {
            if self.group.quit.is_set()? {
                return Ok(());
            }
            let now = Instant::now();
            if close_deadline.is_none() && self.signals.client_closed.is_set()? {
                close_deadline = Some(now + CLIENT_CLOSE_GRACE);
            }
            if let Some(status) = worker.process.try_wait()? {
                unsafe { WaitForSingleObject(self.signals.output_done.raw(), 2000) };
                if close_deadline.is_some() || self.signals.client_closed.is_set()? {
                    return Ok(());
                }
                return Err(io::Error::other(format!(
                    "Official MCP exited unexpectedly ({status})"
                )));
            }
            let ready = self.signals.ready.is_set()?;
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
            let mut timeout = deadline.map_or(INFINITE, |time| {
                time.saturating_duration_since(now).as_millis().max(1) as u32
            });
            if let Some(tray) = &self.tray {
                if !tray.refresh(ready) {
                    if !tray_warning {
                        eprintln!("GPUtw MCP: Windows notification area is unavailable. Retrying.");
                        tray_warning = true;
                    }
                    timeout = timeout.min(1000);
                }
            }
            self.deliver_notices(now);
            if !self.notices.is_empty() {
                timeout = timeout.min(500);
            }

            let mut handles = vec![self.group.quit.raw(), raw(&worker.process)];
            if close_deadline.is_none() {
                handles.push(self.signals.client_closed.raw());
            }
            if !ready {
                handles.push(self.signals.ready.raw());
            }
            let watch_index = self.watch.as_ref().map(|watch| {
                handles.push(watch.done.raw());
                handles.len() as u32 - 1
            });
            let owner_index = handles.len() as u32;
            if !self.owns_tray {
                handles.push(self.group.owner.raw());
            }
            let count = handles.len() as u32;
            let result = unsafe {
                MsgWaitForMultipleObjects(count, handles.as_ptr(), 0, timeout, QS_ALLINPUT)
            };
            if result == WAIT_FAILED {
                return Err(io::Error::last_os_error());
            }
            if result == WAIT_OBJECT_0 + count {
                tray::dispatch_messages();
            } else if watch_index.is_some_and(|index| result == WAIT_OBJECT_0 + index) {
                self.finish_watch();
            } else if !self.owns_tray
                && (result == WAIT_OBJECT_0 + owner_index
                    || result == WAIT_ABANDONED_0 + owner_index)
            {
                self.owns_tray = true;
                let info = tray::Lifetime {
                    quit: self.group.quit.raw(),
                    client_closed: self.signals.client_closed.raw(),
                    child: raw(&worker.process),
                };
                match Tray::new(self.group.outlet.window_class(), info) {
                    Ok(tray) => {
                        tray.set_key_line(self.key_line.clone());
                        self.tray = Some(tray);
                    }
                    Err(error) => eprintln!("GPUtw MCP: Could not create the tray window: {error}"),
                }
            }
        }
    }

    fn finish_watch(&mut self) {
        let Some(watch) = self.watch.take() else {
            return;
        };
        let Ok(Some(check)) = watch.result.try_recv() else {
            return;
        };
        self.key_line = key_line(self.source, self.name.as_ref(), Some(check.state));
        if let Some(tray) = &self.tray {
            tray.set_key_line(self.key_line.clone());
        }
        let Some(name) = self.name.clone() else {
            return;
        };
        match plan_notice(&name, check, |stage| claim_reminder(&name, stage)) {
            NoticePlan::Show { notice, reminder } => self.notices.push(PendingNotice {
                notice,
                deadline: Instant::now() + NOTICE_DELIVERY_WINDOW,
                reminder: reminder.map(|stage| (name, stage)),
            }),
            NoticePlan::Release(stage) => release_reminder(&name, stage),
            NoticePlan::Nothing => {}
        }
    }

    /// Retries until this group's tray icon accepts the notice or the window passes. A
    /// reminder that was never shown is released so a later connection shows it; any other
    /// notice is then shown with a temporary icon of its own.
    fn deliver_notices(&mut self, now: Instant) {
        let outlet = &self.group.outlet;
        let leftovers = sweep_notices(&mut self.notices, now, |notice| outlet.deliver(notice));
        for notice in leftovers.alone {
            show_alone_in_background(notice);
        }
        for (name, stage) in leftovers.release {
            release_reminder(&name, stage);
        }
    }
}

impl Drop for Monitor<'_> {
    fn drop(&mut self) {
        // The connection ended before the tray icon took these notices.
        let leftovers = abandon_notices(std::mem::take(&mut self.notices), self.owns_tray);
        for (name, stage) in leftovers.release {
            release_reminder(&name, stage);
        }
        drop(self.tray.take());
        if self.owns_tray {
            unsafe { ReleaseMutex(self.group.owner.raw()) };
        }
        // A rejected or expired key would otherwise go unmentioned. The process is about to
        // exit, so a background thread would die with it: show the notice here, after the
        // worker has stopped and its output has been relayed. This holds up exit for at most
        // REFUSAL_NOTICE_TIME, as a refused connection already does; a client that kills
        // the process sooner takes the notice with it.
        for notice in leftovers.alone {
            self.group.outlet.show(&notice, REFUSAL_NOTICE_TIME);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{check, name};
    use super::*;

    fn pending(state: KeyState, reminder: Option<Reminder>, deadline: Instant) -> PendingNotice {
        let check = check(state, reminder);
        PendingNotice {
            notice: key_notice(&name("school"), &check).unwrap(),
            deadline,
            reminder: reminder.map(|stage| (name("school"), stage)),
        }
    }

    #[test]
    fn delivered_notices_leave_nothing_behind() {
        let later = Instant::now() + NOTICE_DELIVERY_WINDOW;
        let mut notices = vec![
            pending(KeyState::Expiring(3), Some(Reminder::Days3), later),
            pending(KeyState::Rejected, None, later),
        ];
        let mut offered = 0;
        let leftovers = sweep_notices(&mut notices, Instant::now(), |_| {
            offered += 1;
            true
        });
        assert_eq!(offered, 2);
        assert!(notices.is_empty());
        assert_eq!(leftovers, Leftovers::default());
    }

    #[test]
    fn notices_keep_waiting_inside_the_window() {
        let later = Instant::now() + NOTICE_DELIVERY_WINDOW;
        let mut notices = vec![pending(KeyState::Rejected, None, later)];
        let leftovers = sweep_notices(&mut notices, Instant::now(), |_| false);
        assert_eq!(notices.len(), 1);
        assert_eq!(leftovers, Leftovers::default());
    }

    #[test]
    fn past_the_window_reminders_are_released_and_other_notices_show_alone() {
        let now = Instant::now();
        let reminder = pending(KeyState::Expiring(3), Some(Reminder::Days3), now);
        let rejected = pending(KeyState::Rejected, None, now);
        let alone = rejected.notice.clone();
        let mut notices = vec![reminder, rejected];
        let leftovers = sweep_notices(&mut notices, now, |_| panic!("too late to deliver"));
        assert!(notices.is_empty());
        assert_eq!(
            leftovers,
            Leftovers {
                alone: vec![alone],
                release: vec![(name("school"), Reminder::Days3)],
            }
        );
    }

    #[test]
    fn an_ended_connection_releases_reminders_and_shows_other_notices_alone() {
        let later = Instant::now() + NOTICE_DELIVERY_WINDOW;
        let rejected = pending(KeyState::Rejected, None, later);
        let alone = rejected.notice.clone();
        let notices = vec![
            pending(KeyState::Expiring(0), Some(Reminder::Today), later),
            rejected,
        ];
        assert_eq!(
            abandon_notices(notices, false),
            Leftovers {
                alone: vec![alone],
                release: vec![(name("school"), Reminder::Today)],
            }
        );
    }

    #[test]
    fn an_ended_connection_that_owned_the_tray_only_releases_reminders() {
        let later = Instant::now() + NOTICE_DELIVERY_WINDOW;
        let notices = vec![
            pending(KeyState::Expiring(0), Some(Reminder::Today), later),
            pending(KeyState::Expired, None, later),
        ];
        assert_eq!(
            abandon_notices(notices, true),
            Leftovers {
                alone: Vec::new(),
                release: vec![(name("school"), Reminder::Today)],
            }
        );
    }
}
