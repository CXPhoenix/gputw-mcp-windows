//! The process behind `gputw-mcp.exe --web`.

use super::bridge::{probe_path, Bridge, Mcp};
use super::settings::{Mode, Settings};
use super::state::{Phase, Publisher, Status};
use super::tunnel::{self, Sign};
use super::{cloudflared, control, port, secrets, server, Ended, CLIENT_NAME};
use crate::clock::{format_local, Clock, SystemClock};
use crate::connections;
use crate::data::DataDir;
use crate::http;
use crate::instance;
use crate::keys::resolve::{self, KeySource};
use crate::keys::secret::Secret;
use crate::keys::vault::CredentialVault;
use crate::notice::{self, Notice, NoticeAction};
use crate::session::{self, Group, Signals, Worker};
use crate::text::t;
use crate::update::download::Verified;
use crate::win::{shared, Handle};
use std::env;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::ptr::null;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows_sys::Win32::System::Threading::{CreateMutexW, ResetEvent};

/// Next to the launcher's other data. It starts anew with every start.
pub const LOG_NAME: &str = "web-access.log";
const MAX_LOG: u64 = 1_048_576;
const MAX_LINE: u64 = 16_384;

/// The server gets less time than the 25 seconds after which `session` gives up on it.
const SERVER_LIMIT: Duration = Duration::from_secs(20);
/// How long the first connection to Cloudflare may take. Falling back from QUIC to HTTP/2
/// needs several attempts.
const CONNECT_LIMIT: Duration = Duration::from_secs(120);
/// How often the process looks whether it should stop.
const TICK: Duration = Duration::from_millis(250);
/// Waits between starts of a fixed tunnel that keeps ending.
const RESTART_DELAYS: [u64; 5] = [2, 5, 15, 30, 60];
/// A tunnel that lived this long starts over with the shortest delay.
const STABLE: Duration = Duration::from_secs(300);
/// A new address that still does not answer from here is announced anyway: another network
/// may know it already.
const ANNOUNCE_AFTER: Duration = Duration::from_secs(90);
/// The name of a temporary tunnel appears 4 to 8 seconds after its connection.
const NAME_DELAY: Duration = Duration::from_secs(10);
const CHECK_INTERVAL: Duration = Duration::from_secs(5);
const RECHECK_INTERVAL: Duration = Duration::from_secs(60);
/// How long a new name gets when nobody can say whether it exists already.
const NAME_WAIT: Duration = Duration::from_secs(30);
/// How long a notice waits for the tray icon.
const NOTICE_WINDOW: Duration = Duration::from_secs(20);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The log, with every secret of the URL blanked out: cloudflared names the whole URL when a
/// request fails.
struct Log {
    file: Mutex<Option<File>>,
    secrets: Mutex<Vec<Secret>>,
}

impl Log {
    fn create(folder: &Path) -> Self {
        let file = fs::create_dir_all(folder)
            .and_then(|()| File::create(folder.join(LOG_NAME)))
            .ok();
        Self {
            file: Mutex::new(file),
            secrets: Mutex::new(Vec::new()),
        }
    }

    fn hide(&self, secret: &Secret) {
        lock(&self.secrets).extend(Secret::new(secret.expose().to_owned()));
    }

    fn raw(&self, line: &str) {
        let mut line: String = line.chars().filter(|c| !c.is_control()).collect();
        for secret in lock(&self.secrets).iter() {
            line = line.replace(secret.expose(), "…");
        }
        line.push_str("\r\n");
        let mut file = lock(&self.file);
        let Some(file) = file.as_mut() else {
            return;
        };
        if file.metadata().is_ok_and(|data| data.len() > MAX_LOG) {
            let _ = file.set_len(0);
            let _ = io::Seek::rewind(file);
        }
        let _ = file.write_all(line.as_bytes());
    }

    fn note(&self, line: &str) {
        let clock = SystemClock;
        let time = format_local(clock.now(), clock.utc_offset());
        self.raw(&format!("{time} {line}"));
    }
}

/// What the supervisor learns from its helpers.
enum Event {
    Sign(Sign),
    /// cloudflared has ended.
    Exited,
    /// Whether the public address leads to this process.
    Reachable(bool),
}

#[derive(Default)]
struct Tunnel {
    worker: Option<Worker>,
    /// No other one may be started any more.
    closed: bool,
}

/// Shared between the supervisor and the main thread.
struct Shared {
    ended: OnceLock<Ended>,
    tunnel: Mutex<Tunnel>,
    /// Whether the URL has worked, so that its end is news.
    was_up: AtomicBool,
}

impl Shared {
    fn stop_tunnel(&self) {
        // Dropping the worker ends it.
        lock(&self.tunnel).worker = None;
    }

    fn close_tunnel(&self) {
        let mut tunnel = lock(&self.tunnel);
        tunnel.closed = true;
        tunnel.worker = None;
    }

    fn is_closed(&self) -> bool {
        lock(&self.tunnel).closed
    }
}

struct Tools {
    program: Verified,
    config: PathBuf,
    token: Option<Secret>,
}

struct Supervisor {
    settings: Settings,
    tools: Option<Tools>,
    publisher: Publisher,
    shared: Arc<Shared>,
    signals: Arc<Signals>,
    bridge: Arc<Bridge>,
    mcp: Arc<Mcp>,
    probe: String,
    log: Arc<Log>,
    window_class: String,
    stop: Handle,
    renew: Handle,
}

pub fn run() -> u8 {
    let suffix = match instance::suffix() {
        Ok(suffix) => suffix,
        Err(_) => return Ended::Failed as u8,
    };
    // Before the log, which the process that already runs is writing.
    let _single = match single(&suffix) {
        Ok(Some(single)) => single,
        Ok(None) => return Ended::AlreadyRunning as u8,
        Err(_) => return Ended::Failed as u8,
    };
    let log = Arc::new(match DataDir::user() {
        Ok(dir) => Log::create(dir.root()),
        Err(_) => return Ended::Failed as u8,
    });
    let ended = match prepare(&suffix, &log) {
        Ok(ended) | Err(ended) => ended,
    };
    log.note(&format!("ended: {}", ended.as_str()));
    ended as u8
}

fn failed(log: &Log, what: &str, error: &dyn std::fmt::Display, ended: Ended) -> Ended {
    log.note(&format!("{what}: {error}"));
    ended
}

/// `None` when web access already runs in this group.
fn single(suffix: &str) -> io::Result<Option<Handle>> {
    let name = control::mutex_name(suffix);
    let raw = unsafe { CreateMutexW(null(), 0, name.as_ptr()) };
    let existed = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    let handle = shared(Handle::new(raw)?)?;
    Ok((!existed).then_some(handle))
}

fn prepare(suffix: &str, log: &Arc<Log>) -> Result<Ended, Ended> {
    let other =
        |what: &'static str| move |error: io::Error| failed(log, what, &error, Ended::Failed);
    let group = Group::open().map_err(other("group"))?;
    if group.quit.is_set().map_err(other("group"))? {
        return Err(Ended::Stopped);
    }
    let (stop, renew) = control::stop_event(suffix)
        .and_then(|stop| Ok((stop, control::renew_event(suffix)?)))
        .map_err(other("events"))?;
    // Left set if someone asked the previous process to stop a moment too late.
    unsafe {
        ResetEvent(stop.raw());
        ResetEvent(renew.raw());
    }

    let dir = DataDir::user().map_err(other("data folder"))?;
    let mut settings = Settings::load(&dir).map_err(other("settings"))?;
    log.note(&format!("starting: {}", settings.to_json()));
    let vault = CredentialVault::web().map_err(other("vault"))?;
    let secret = secrets::url_secret(&vault).map_err(other("URL secret"))?;
    log.hide(&secret);
    let tools = settings
        .mode
        .needs_tunnel()
        .then(|| find_tools(&settings, &vault, log))
        .transpose()?;

    let listener = port::listen(settings.mode, settings.port)
        .map_err(|error| failed(log, "port", &error, Ended::PortInUse))?;
    let port = listener.local_addr().map_err(other("port"))?.port();
    if port != settings.port {
        log.note(&format!("port {} is in use; using {port}", settings.port));
        // For this run only. The saved choice stays.
        settings.port = port;
    }
    let mut resolution = session::resolve_key(settings.key.as_ref())
        .map_err(|error| failed(log, "key", &error, Ended::Key))?;
    // Only a key the user has named may stand behind a URL. The old user variable would
    // step in unnoticed when no default key is set.
    if resolution.source == KeySource::Registry {
        log.note("key: no default key; GPUTW_API_KEY is not used for web access");
        return Err(Ended::Key);
    }
    let status = Status {
        phase: Phase::Starting,
        mode: settings.mode,
        port: settings.port,
        key: resolution.name.clone(),
        origin: None,
    };
    let publisher = Publisher::new(suffix, &status).map_err(other("status"))?;
    let _registration =
        connections::register_as(CLIENT_NAME, resolution.name.as_ref(), resolution.source).ok();

    let signals = Arc::new(Signals::new().map_err(other("events"))?);
    let (worker, input, output) = Worker::official(resolution.secret.as_ref(), foreign_variables())
        .map_err(|error| failed(log, "MCP server", &error, Ended::Server))?;
    drop(resolution.secret.take());
    let bridge = Arc::new(Bridge::new(input));
    let background = |name: &str, work: Box<dyn FnOnce() + Send>| {
        thread::Builder::new()
            .name(name.into())
            .spawn(work)
            .map(|_| ())
            .map_err(other("thread"))
    };
    let (pump, done) = (Arc::clone(&bridge), Arc::clone(&signals));
    background(
        "MCP output",
        Box::new(move || {
            pump.pump(BufReader::new(output));
            done.output_done.signal();
        }),
    )?;

    // Not a secret worth keeping: it only shows that an address leads here.
    let nonce = secrets::random().map_err(other("check"))?;
    let probe = nonce.expose().to_owned();
    let journal = Arc::clone(log);
    let mcp = Arc::new(Mcp::new(
        Arc::clone(&bridge),
        &secret,
        probe.clone(),
        Box::new(move |line| journal.note(line)),
    ));
    drop(secret);
    server::start(listener, Arc::clone(&mcp) as Arc<dyn server::Service>)
        .map_err(other("server"))?;

    let shared = Arc::new(Shared {
        ended: OnceLock::new(),
        tunnel: Mutex::default(),
        was_up: AtomicBool::new(false),
    });
    let supervisor = Supervisor {
        settings,
        tools,
        publisher,
        shared: Arc::clone(&shared),
        signals: Arc::clone(&signals),
        bridge,
        mcp,
        probe,
        log: Arc::clone(log),
        window_class: group.window_class.clone(),
        stop,
        renew,
    };
    background(
        "GPUtw web supervisor",
        Box::new(move || supervisor.run(status)),
    )?;

    let result = session::watch_over(&group, &signals, &resolution, worker);
    // Before the supervisor learns that it is over and names a reason of its own.
    let reason = shared.ended.get().copied();
    shared.close_tunnel();
    let ended = match (reason, result) {
        (Some(ended), _) => ended,
        (None, Ok(())) => Ended::Stopped,
        (None, Err(error)) => failed(log, "MCP server", &error, Ended::Server),
    };
    // A start that fails is reported by whoever asked for it.
    if ended != Ended::Stopped && shared.was_up.load(Ordering::Relaxed) {
        let notice = Notice {
            title: t().web_notice_ended_title.to_owned(),
            body: ended.message().to_owned(),
            action: NoticeAction::Web,
            warning: true,
        };
        if !notice::deliver(&group.window_class, &notice) {
            notice::show_alone(&notice, session::REFUSAL_NOTICE_TIME);
        }
    }
    Ok(ended)
}

/// The program this was started from may have been started by an AI tool with GPUtw variables
/// of its own. They could offer `exec-in-instance` or send the key to another server.
fn foreign_variables() -> impl Iterator<Item = OsString> {
    env::vars_os()
        .map(|(name, _)| name)
        .filter(|name| is_foreign(name))
}

fn is_foreign(name: &OsStr) -> bool {
    let name = name.to_string_lossy().to_ascii_uppercase();
    // The key itself has been set by then.
    name.starts_with("GPUTW_") && name != resolve::VARIABLE
}

/// Everything a tunnel needs, checked before anything is started.
fn find_tools(settings: &Settings, vault: &CredentialVault, log: &Log) -> Result<Tools, Ended> {
    let token = if settings.mode == Mode::Fixed {
        if settings.hostname.is_none() {
            return Err(Ended::NoHostname);
        }
        let token = secrets::tunnel_token(vault)
            .map_err(|error| failed(log, "tunnel token", &error, Ended::Failed))?;
        Some(token.ok_or(Ended::NoToken)?)
    } else {
        None
    };
    let program = cloudflared::installed()
        .map_err(|error| failed(log, "cloudflared", &error, Ended::NoCloudflared))?;
    cloudflared::clean_old();
    let config = cloudflared::folder()
        .map(|folder| folder.join("empty.yml"))
        .and_then(|path| fs::write(&path, "{}\n").map(|()| path))
        .map_err(|error| failed(log, "configuration", &error, Ended::Failed))?;
    Ok(Tools {
        program,
        config,
        token,
    })
}

impl Supervisor {
    fn run(self, status: Status) {
        let ended = self.supervise(status);
        // First, so that nobody can still use the URL while the rest shuts down.
        self.shared.close_tunnel();
        let _ = self.shared.ended.set(ended);
        self.signals.client_closed.signal();
        self.bridge.close();
        // Published until the process ends, so that nothing looks stopped too early.
        std::mem::forget(self.publisher);
    }

    fn supervise(&self, mut status: Status) -> Ended {
        match self.handshake() {
            None => return Ended::Stopped,
            Some(false) => {
                self.log.note("the MCP server did not answer");
                return Ended::Server;
            }
            Some(true) => {}
        }
        self.signals.ready.signal();
        match (&self.tools, self.settings.mode) {
            (Some(tools), mode) => {
                if mode == Mode::Fixed {
                    let host = self.settings.hostname.as_deref().unwrap_or_default();
                    status.origin = Some(format!("https://{host}"));
                }
                self.tunnel(tools, status)
            }
            (None, _) => {
                status.phase = Phase::Ready;
                status.origin = Some(format!("http://127.0.0.1:{}", self.settings.port));
                self.publisher.publish(&status);
                self.shared.was_up.store(true, Ordering::Relaxed);
                while !self.should_stop() {
                    thread::sleep(TICK);
                }
                Ended::Stopped
            }
        }
    }

    /// Whether the MCP server works. `None` when the user stopped web access meanwhile.
    fn handshake(&self) -> Option<bool> {
        let (sender, result) = mpsc::channel();
        let bridge = Arc::clone(&self.bridge);
        let started = thread::Builder::new()
            .name("MCP handshake".into())
            .spawn(move || sender.send(bridge.initialize(SERVER_LIMIT).is_ok()));
        if started.is_err() {
            return Some(false);
        }
        loop {
            if self.should_stop() {
                return None;
            }
            match result.recv_timeout(TICK) {
                Ok(works) => return Some(works),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Some(false),
            }
        }
    }

    /// Also takes over a renewed secret.
    fn should_stop(&self) -> bool {
        if self.renew.is_set().unwrap_or(false) {
            unsafe { ResetEvent(self.renew.raw()) };
            let secret = CredentialVault::web()
                .and_then(|vault| secrets::existing_url_secret(&vault))
                .ok()
                .flatten();
            match secret {
                Some(secret) => {
                    self.log.hide(&secret);
                    self.mcp.renew(&secret);
                    self.log.note("the secret part of the URL has changed");
                }
                // The old URL must not go on working when the user wanted it gone.
                None => return true,
            }
        }
        self.shared.is_closed() || self.stop.is_set().unwrap_or(true)
    }

    fn tunnel(&self, tools: &Tools, mut status: Status) -> Ended {
        let fixed = self.settings.mode == Mode::Fixed;
        let first_deadline = Instant::now() + CONNECT_LIMIT;
        let mut was_connected = false;
        let mut failures = 0;
        loop {
            status.phase = Phase::Starting;
            self.publisher.publish(&status);
            let begun = Instant::now();
            let deadline = (!was_connected).then_some(first_deadline);
            let ended = self.one_tunnel(tools, &mut status, deadline, &mut was_connected);
            self.shared.stop_tunnel();
            match ended {
                Some(ended) => return ended,
                None if !fixed && was_connected => return Ended::TemporaryEnded,
                None if !fixed => return Ended::NoConnection,
                None => {}
            }
            // A fixed address stays the same, so the tunnel can simply be started again.
            if begun.elapsed() >= STABLE {
                failures = 0;
            }
            let delay = RESTART_DELAYS[failures.min(RESTART_DELAYS.len() - 1)];
            failures += 1;
            self.log.note(&format!(
                "cloudflared ended; starting it again in {delay} s"
            ));
            status.phase = Phase::Starting;
            self.publisher.publish(&status);
            let resume = Instant::now() + Duration::from_secs(delay);
            while Instant::now() < resume {
                if self.should_stop() {
                    return Ended::Stopped;
                }
                if !was_connected && Instant::now() >= first_deadline {
                    return Ended::NoConnection;
                }
                thread::sleep(TICK);
            }
        }
    }

    /// Runs cloudflared once. `None` when it ended by itself.
    fn one_tunnel(
        &self,
        tools: &Tools,
        status: &mut Status,
        deadline: Option<Instant>,
        was_connected: &mut bool,
    ) -> Option<Ended> {
        let options = tunnel::Options {
            mode: self.settings.mode,
            port: self.settings.port,
            protocol: self.settings.protocol,
            token: tools.token.as_ref(),
            config: &tools.config,
        };
        let mut command = tunnel::command(tools.program.path(), &options);
        let errors = {
            // Locked, so that the main thread either prevents this one or ends it.
            let mut tunnel = lock(&self.shared.tunnel);
            if tunnel.closed {
                return Some(Ended::Stopped);
            }
            let mut worker = match Worker::spawn(&mut command) {
                Ok(worker) => worker,
                Err(error) => return Some(failed(&self.log, "cloudflared", &error, Ended::Failed)),
            };
            let errors = worker.process.stderr.take();
            tunnel.worker = Some(worker);
            errors
        };
        // It holds the token.
        drop(command);
        let (sender, events) = mpsc::channel();
        if let Some(errors) = errors {
            let (log, sender) = (Arc::clone(&self.log), sender.clone());
            let _ = thread::Builder::new()
                .name("cloudflared log".into())
                .spawn(move || follow_log(errors, &log, &sender));
        }
        // Ends the check of an address that is no longer used.
        let checking = Checking::default();
        self.follow(events, &sender, &checking, status, deadline, was_connected)
    }

    fn follow(
        &self,
        events: Receiver<Event>,
        sender: &Sender<Event>,
        checking: &Checking,
        status: &mut Status,
        deadline: Option<Instant>,
        was_connected: &mut bool,
    ) -> Option<Ended> {
        let fixed = self.settings.mode == Mode::Fixed;
        let mut connected: Option<Instant> = None;
        let mut announced = false;
        let mut rejections = 0;
        let mut rejected_since: Option<Instant> = None;
        loop {
            if self.should_stop() {
                return Some(Ended::Stopped);
            }
            match events.recv_timeout(TICK) {
                Ok(Event::Sign(Sign::Invalid)) if fixed => return Some(Ended::TokenRejected),
                Ok(Event::Sign(Sign::Rejected)) => {
                    rejections += 1;
                    rejected_since.get_or_insert_with(Instant::now);
                }
                Ok(Event::Sign(Sign::Address(host))) if !fixed && status.origin.is_none() => {
                    status.origin = Some(format!("https://{host}"));
                }
                Ok(Event::Sign(Sign::Connected)) if connected.is_some() => {
                    rejections = 0;
                    rejected_since = None;
                }
                Ok(Event::Sign(Sign::Connected)) => {
                    rejections = 0;
                    rejected_since = None;
                    connected = Some(Instant::now());
                    *was_connected = true;
                    // cloudflared names the address first. Without one there is no use.
                    if status.origin.is_none() {
                        self.log.note("cloudflared did not name an address");
                        return Some(Ended::NoConnection);
                    }
                    self.shared.was_up.store(true, Ordering::Relaxed);
                    status.phase = Phase::Checking;
                    self.publisher.publish(status);
                    self.check(status, sender.clone(), checking);
                }
                Ok(Event::Reachable(works)) => {
                    status.phase = if works { Phase::Ready } else { Phase::Checking };
                    self.publisher.publish(status);
                }
                Ok(Event::Exited) | Err(RecvTimeoutError::Disconnected) => return None,
                Ok(Event::Sign(_)) | Err(RecvTimeoutError::Timeout) => {}
            }
            // cloudflared itself would go on forever. Trouble at Cloudflare can look the same,
            // so a tunnel that has worked gets time, and one that still works is left alone.
            let patience = match (*was_connected, fixed) {
                // A new token can need a moment until all of Cloudflare knows it.
                (false, _) => Duration::from_secs(15),
                (true, false) => Duration::from_secs(60),
                (true, true) => Duration::from_secs(600),
            };
            if (fixed || *was_connected)
                && rejections >= 3
                && status.phase != Phase::Ready
                && rejected_since.is_some_and(|since| since.elapsed() >= patience)
            {
                return Some(if fixed {
                    Ended::TokenRejected
                } else {
                    // Cloudflare forgets a free tunnel that was away for too long.
                    Ended::TemporaryEnded
                });
            }
            match connected {
                None if deadline.is_some_and(|deadline| Instant::now() >= deadline) => {
                    return Some(Ended::NoConnection);
                }
                // Every start has a new address, so every start says so.
                Some(since)
                    if !fixed
                        && !announced
                        && (status.phase == Phase::Ready || since.elapsed() >= ANNOUNCE_AFTER) =>
                {
                    announced = true;
                    self.announce();
                }
                _ => {}
            }
        }
    }

    /// Asks for the public address until it leads here, and then now and then whether it
    /// still does.
    fn check(&self, status: &Status, sender: Sender<Event>, checking: &Checking) {
        let Some(host) = status
            .origin
            .as_deref()
            .and_then(|origin| origin.strip_prefix("https://"))
            .map(str::to_owned)
        else {
            return;
        };
        let path = probe_path(&self.probe);
        let expected = self.probe.clone();
        let new_name = self.settings.mode == Mode::Temporary;
        let over = Arc::clone(&checking.0);
        let log = Arc::clone(&self.log);
        let _ = thread::Builder::new()
            .name("GPUtw web check".into())
            .spawn(move || {
                let pause = |time: Duration| {
                    let end = Instant::now() + time;
                    while Instant::now() < end {
                        if over.load(Ordering::Relaxed) {
                            return false;
                        }
                        thread::sleep(TICK);
                    }
                    true
                };
                // Whoever is asked too early remembers for a minute that there is no such
                // name. Where the public DNS cannot be asked, waiting has to do.
                let begun = Instant::now();
                if new_name && !pause(NAME_DELAY) {
                    return;
                }
                while !http::name_exists(&host).unwrap_or(begun.elapsed() >= NAME_WAIT) {
                    if !pause(CHECK_INTERVAL) {
                        return;
                    }
                }
                let mut last = None;
                let mut misses = 0;
                loop {
                    let problem = match http::get(&host, &path, None) {
                        Ok(answer)
                            if answer.status == 200
                                && String::from_utf8_lossy(&answer.body).contains(&expected) =>
                        {
                            String::new()
                        }
                        Ok(answer) => format!("HTTP {}", answer.status),
                        Err(error) => error.to_string(),
                    };
                    let works = problem.is_empty();
                    misses = if works { 0 } else { misses + 1 };
                    if last.as_ref() != Some(&problem) {
                        log.note(&if works {
                            format!("https://{host} works")
                        } else {
                            format!("https://{host} does not lead here: {problem}")
                        });
                        last = Some(problem);
                    }
                    // A single miss of an address that works means little.
                    if works || misses == 2 {
                        let _ = sender.send(Event::Reachable(works));
                    }
                    let wait = if works {
                        RECHECK_INTERVAL
                    } else {
                        CHECK_INTERVAL
                    };
                    if !pause(wait) {
                        return;
                    }
                }
            });
    }

    /// Reminds the user that a temporary address replaces the one from last time.
    fn announce(&self) {
        let notice = Notice {
            title: t().web_notice_temporary_title.to_owned(),
            body: t().web_notice_temporary_body.to_owned(),
            action: NoticeAction::Web,
            warning: true,
        };
        let class = self.window_class.clone();
        let _ = thread::Builder::new()
            .name("GPUtw web notice".into())
            .spawn(move || {
                let deadline = Instant::now() + NOTICE_WINDOW;
                while !notice::deliver(&class, &notice) {
                    if Instant::now() >= deadline {
                        notice::show_alone(&notice, session::REFUSAL_NOTICE_TIME);
                        return;
                    }
                    thread::sleep(Duration::from_millis(500));
                }
            });
    }
}

/// Ends the check of an address when dropped.
#[derive(Default)]
struct Checking(Arc<AtomicBool>);

impl Drop for Checking {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

fn follow_log(errors: impl Read, log: &Log, events: &Sender<Event>) {
    let mut errors = BufReader::new(errors);
    let mut line = Vec::new();
    while matches!((&mut errors).take(MAX_LINE).read_until(b'\n', &mut line), Ok(count) if count > 0)
    {
        let text = String::from_utf8_lossy(&line);
        log.raw(&text);
        if let Some(sign) = tunnel::read_sign(&text) {
            let _ = events.send(Event::Sign(sign));
        }
        line.clear();
    }
    let _ = events.send(Event::Exited);
}

/// For the interface: where the log is.
pub fn log_path(dir: &DataDir) -> PathBuf {
    dir.root().join(LOG_NAME)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::TestDir;

    #[test]
    fn the_log_never_shows_a_secret() {
        let test = TestDir::create();
        let log = Log::create(test.dir.root());
        for secret in ["first-secret", "second-secret"] {
            log.hide(&Secret::new(secret.into()).unwrap());
        }
        log.raw("ERR dest=https://a.trycloudflare.com/mcp/first-secret\u{1b}[0m\r\n");
        log.note("POST /mcp/second-secret");
        let text = fs::read_to_string(log_path(&test.dir)).unwrap();
        assert!(!text.contains("-secret"), "{text}");
        assert!(
            text.contains("/mcp/…") && !text.contains('\u{1b}'),
            "{text}"
        );
        assert_eq!(text.lines().count(), 2);
    }

    #[test]
    fn variables_of_another_program_do_not_reach_the_server() {
        for name in [
            "GPUTW_API_BASE",
            "gputw_mcp_allow_exec",
            "GPUTW_TRANSFER_BASE",
        ] {
            assert!(is_foreign(OsStr::new(name)), "{name}");
        }
        for name in ["GPUTW_API_KEY", "PATH", "NODE_EXTRA_CA_CERTS"] {
            assert!(!is_foreign(OsStr::new(name)), "{name}");
        }
    }

    #[test]
    fn the_log_starts_over_when_it_is_full() {
        let test = TestDir::create();
        let log = Log::create(test.dir.root());
        let line = "x".repeat(1_000);
        for _ in 0..1_100 {
            log.raw(&line);
        }
        assert!(fs::metadata(log_path(&test.dir)).unwrap().len() < MAX_LOG);
        let text = fs::read(log_path(&test.dir)).unwrap();
        assert_eq!(text[0], b'x');
    }

    #[test]
    fn the_log_of_cloudflared_becomes_events() {
        let test = TestDir::create();
        let log = Log::create(test.dir.root());
        let (sender, events) = mpsc::channel();
        let lines =
            "INF |  https://a-b.trycloudflare.com  |\nnothing\nINF Registered tunnel connection\n";
        follow_log(lines.as_bytes(), &log, &sender);
        drop(sender);
        let signs: Vec<Option<Sign>> = events
            .iter()
            .map(|event| match event {
                Event::Sign(sign) => Some(sign),
                _ => None,
            })
            .collect();
        assert_eq!(
            signs,
            [
                Some(Sign::Address("a-b.trycloudflare.com".into())),
                Some(Sign::Connected),
                None
            ]
        );
    }
}
