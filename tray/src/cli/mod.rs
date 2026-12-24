//! `gputw-mcp-cli`: console commands for keys and connections.

pub mod keys;
pub mod skill;
#[cfg(test)]
mod testing;
pub mod web;

use crate::args;
use crate::clock::{Clock, SystemClock};
use crate::connections::{self, Connection};
use crate::console;
use crate::data::DataDir;
#[cfg(windows)]
use crate::gui::dialogs;
use crate::keys::legacy::{LegacyEnv, UserEnvironment};
use crate::keys::manager::{KeyError, KeyManager};
use crate::keys::name::KeyName;
use crate::keys::probe::{GpuTwProber, Prober};
use crate::keys::resolve;
use crate::keys::secret::Secret;
use crate::keys::vault::{self, SystemVault, Vault};
use crate::mcp_config;
use crate::package;
use crate::skill::bundle::Bundle;
use crate::text::{fill, t};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::path::PathBuf;
#[cfg(windows)]
use std::ptr::null_mut;

pub const SCHEMA_VERSION: u64 = 1;
const MAX_STDIN: u64 = 4_096;
const CLI_PRODUCT: &str = package::by_system(
    "GPUtw MCP CLI for Windows",
    "GPUtw MCP CLI for macOS",
    "GPUtw MCP CLI for Linux",
);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Exit {
    Success = 0,
    Error = 1,
    Usage = 2,
    NotFound = 3,
    Rejected = 4,
    Unreachable = 5,
    Cancelled = 6,
}

#[derive(Debug)]
pub struct Failure {
    pub exit: Exit,
    pub code: &'static str,
    pub message: String,
}

impl Failure {
    pub fn usage(message: impl Into<String>) -> Self {
        Self {
            exit: Exit::Usage,
            code: "usage",
            message: message.into(),
        }
    }

    pub fn error(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            exit: Exit::Error,
            code,
            message: message.into(),
        }
    }

    pub fn not_found(name: &KeyName) -> Self {
        Self {
            exit: Exit::NotFound,
            code: "not-found",
            message: KeyError::NotFound(name.clone()).to_string(),
        }
    }

    pub fn cancelled() -> Self {
        Self {
            exit: Exit::Cancelled,
            code: "cancelled",
            message: t().cli_cancelled.to_owned(),
        }
    }

    pub fn rejected() -> Self {
        Self {
            exit: Exit::Rejected,
            code: "rejected",
            message: t().cli_key_rejected_not_saved.to_owned(),
        }
    }

    pub fn io(error: io::Error) -> Self {
        let code = if vault::is_unavailable(&error) {
            "vault-unavailable"
        } else {
            "io"
        };
        Self::error(code, KeyError::Io(error).to_string())
    }

    pub fn key(error: KeyError) -> Self {
        match error {
            KeyError::NotFound(name) => Self::not_found(&name),
            KeyError::Exists(_) => Self::error("exists", error.to_string()),
            KeyError::Io(error) => Self::io(error),
        }
    }
}

pub struct Report {
    pub exit: Exit,
    pub json: Value,
    pub text: String,
    pub warnings: Vec<String>,
}

impl Report {
    pub fn new(json: Value, text: impl Into<String>) -> Self {
        Self {
            exit: Exit::Success,
            json,
            text: text.into(),
            warnings: Vec::new(),
        }
    }

    pub fn warn(mut self, warning: impl Into<String>) -> Self {
        self.warnings.push(warning.into());
        self
    }

    pub fn with_exit(mut self, exit: Exit) -> Self {
        self.exit = exit;
        self
    }
}

pub trait Prompt {
    /// `Ok(None)` when the person cancelled; `ErrorKind::InvalidData` when the input is not a key.
    fn secret(&mut self, name: &KeyName, from_stdin: bool) -> io::Result<Option<Secret>>;
    /// The token of a Cloudflare tunnel, asked for in the same way.
    fn tunnel_token(&mut self, from_stdin: bool) -> io::Result<Option<Secret>>;
    /// `None` when there is no interactive console to ask on.
    fn confirm(&mut self, question: &str) -> Option<bool>;
}

fn invalid_key_input() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, t().key_input_invalid)
}

/// `--stdin`, then a hidden console prompt, then on Windows a masked window when there is no
/// console, so an AI assistant can run the command without seeing the key.
pub struct ConsolePrompt;

/// Reads what was typed or piped, or asks `window` when there is no console.
fn hidden_input(
    question: &str,
    from_stdin: bool,
    window: impl FnOnce() -> io::Result<Option<Secret>>,
) -> io::Result<Option<Secret>> {
    if from_stdin {
        let mut input = String::new();
        io::stdin()
            .lock()
            .take(MAX_STDIN)
            .read_to_string(&mut input)?;
        let raw = Secret::new(input).ok_or_else(invalid_key_input)?;
        return Secret::from_input(raw.expose())
            .map(Some)
            .ok_or_else(invalid_key_input);
    }
    if console::stdin_is_console() {
        let mut err = io::stderr();
        let _ = write!(err, "{question}");
        let _ = err.flush();
        let secret = console::read_hidden();
        let _ = writeln!(err);
        return match secret {
            // Ctrl+C: the user cancelled, so the command exits with code 6.
            Err(error) if error.kind() == io::ErrorKind::Interrupted => Ok(None),
            secret => secret?.map(Some).ok_or_else(invalid_key_input),
        };
    }
    window()
}

#[cfg(unix)]
fn no_window() -> io::Result<Option<Secret>> {
    Err(io::Error::other(t().cli_needs_terminal))
}

impl Prompt for ConsolePrompt {
    fn secret(&mut self, name: &KeyName, from_stdin: bool) -> io::Result<Option<Secret>> {
        let question = fill(t().cli_enter_secret, &[("name", name.as_str())]);
        #[cfg(windows)]
        let window = || Ok(dialogs::prompt_secret(null_mut(), name));
        #[cfg(unix)]
        let window = no_window;
        hidden_input(&question, from_stdin, window)
    }

    fn tunnel_token(&mut self, from_stdin: bool) -> io::Result<Option<Secret>> {
        let question = format!("{} ", t().web_token_prompt);
        #[cfg(windows)]
        let window = || Ok(dialogs::prompt_tunnel_token(null_mut()));
        #[cfg(unix)]
        let window = no_window;
        hidden_input(&question, from_stdin, window)
    }

    fn confirm(&mut self, question: &str) -> Option<bool> {
        if !console::stdin_is_console() {
            return None;
        }
        let mut err = io::stderr();
        let _ = write!(err, "{question}");
        let _ = err.flush();
        let mut answer = String::new();
        io::stdin().read_line(&mut answer).ok()?;
        Some(matches!(
            answer.trim().to_ascii_lowercase().as_str(),
            "y" | "yes"
        ))
    }
}

pub struct Context<'a> {
    pub vault: &'a dyn Vault,
    /// The secrets of web access.
    pub web_vault: &'a dyn Vault,
    pub prober: &'a dyn Prober,
    pub clock: &'a dyn Clock,
    pub dir: &'a DataDir,
    pub legacy: &'a dyn LegacyEnv,
    pub prompt: &'a mut dyn Prompt,
    pub connections: &'a dyn Fn() -> Vec<Connection>,
    pub client_env: &'a dyn Fn() -> Option<Secret>,
    /// The launcher next to this CLI, for registration commands and web access.
    pub launcher: PathBuf,
    pub in_temp: bool,
    /// The packaged Skill. Tests supply a temporary bundle.
    pub skill_bundle: &'a dyn Fn() -> io::Result<Bundle>,
}

impl Context<'_> {
    pub fn manager(&self) -> KeyManager<'_> {
        KeyManager {
            vault: self.vault,
            prober: self.prober,
            clock: self.clock,
            dir: self.dir,
        }
    }
}

#[derive(Default)]
pub struct Parsed {
    pub positional: Vec<String>,
    values: BTreeMap<String, String>,
    switches: BTreeSet<String>,
}

impl Parsed {
    pub fn value(&self, flag: &str) -> Option<&str> {
        self.values.get(flag).map(String::as_str)
    }

    pub fn switch(&self, flag: &str) -> bool {
        self.switches.contains(flag)
    }
}

pub fn parse(args: &[String], value_flags: &[&str], switches: &[&str]) -> Result<Parsed, Failure> {
    let mut parsed = Parsed::default();
    let mut items = args.iter();
    while let Some(arg) = items.next() {
        if value_flags.contains(&arg.as_str()) {
            let value = items
                .next()
                .ok_or_else(|| Failure::usage(fill(t().cli_missing_value, &[("flag", arg)])))?;
            parsed.values.insert(arg.clone(), value.clone());
        } else if switches.contains(&arg.as_str()) {
            parsed.switches.insert(arg.clone());
        } else if arg.starts_with("--") {
            return Err(Failure::usage(fill(t().cli_unknown_flag, &[("flag", arg)])));
        } else {
            parsed.positional.push(arg.clone());
        }
    }
    Ok(parsed)
}

/// The commands of this system.
fn usage() -> String {
    let all = t().cli_usage;
    if cfg!(windows) {
        return all.to_owned();
    }
    let works = |line: &&str| !line.contains("key import-env");
    all.lines().filter(works).collect::<Vec<_>>().join("\n")
}

pub fn with_schema(value: Value) -> Value {
    let mut object = Map::new();
    object.insert("schemaVersion".to_owned(), json!(SCHEMA_VERSION));
    if let Value::Object(fields) = value {
        object.extend(fields);
    }
    Value::Object(object)
}

pub fn run(
    args: Vec<OsString>,
    cx: &mut Context,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Exit {
    let json = args.iter().any(|arg| arg == "--json");
    let result = if args::contains_secret(&args) {
        Err(Failure::usage(t().secret_argument))
    } else {
        match args
            .into_iter()
            .map(OsString::into_string)
            .collect::<Result<Vec<_>, _>>()
        {
            Ok(mut words) => {
                words.retain(|word| word != "--json");
                dispatch(&words, cx)
            }
            Err(_) => Err(Failure::usage(usage())),
        }
    };
    emit(result, json, out, err)
}

fn dispatch(words: &[String], cx: &mut Context) -> Result<Report, Failure> {
    match words.split_first() {
        Some((command, rest)) if command == "key" => keys::run(rest, cx),
        Some((command, rest)) if command == "connections" => keys::connections(rest, cx),
        Some((command, rest)) if command == "skill" => skill::run(rest, cx),
        Some((command, rest)) if command == "web" => web::run(rest, cx),
        Some((command, _)) if command == "--stdio" => Err(Failure::usage(t().cli_no_stdio)),
        Some((command, [])) if command == "--version" => {
            let version = env!("CARGO_PKG_VERSION");
            let mut build = json!({ "version": version });
            // The packaging scripts refuse such a build.
            if cfg!(feature = "update-test") {
                build["updateTest"] = json!(true);
            }
            Ok(Report::new(build, format!("{CLI_PRODUCT} {version}")))
        }
        _ => Err(Failure::usage(usage())),
    }
}

fn emit(
    result: Result<Report, Failure>,
    json: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Exit {
    match result {
        Ok(report) => {
            for warning in &report.warnings {
                let _ = writeln!(err, "{warning}");
            }
            if json {
                let _ = writeln!(out, "{}", with_schema(report.json));
            } else if !report.text.is_empty() {
                let _ = writeln!(out, "{}", report.text);
            }
            report.exit
        }
        Err(failure) => {
            if json {
                let error =
                    json!({ "error": { "code": failure.code, "message": failure.message } });
                let _ = writeln!(out, "{}", with_schema(error));
            }
            let _ = writeln!(err, "gputw-mcp-cli: {}", failure.message);
            failure.exit
        }
    }
}

pub fn main(args: Vec<OsString>) -> u8 {
    let mut out = io::stdout().lock();
    let mut err = io::stderr().lock();
    let services =
        SystemVault::current().and_then(|vault| Ok((vault, SystemVault::web()?, DataDir::user()?)));
    let (vault, web_vault, dir) = match services {
        Ok(services) => services,
        Err(error) => {
            let _ = writeln!(err, "gputw-mcp-cli: {error}");
            return Exit::Error as u8;
        }
    };
    let mut prompt = ConsolePrompt;
    let list = || connections::list().unwrap_or_default();
    let launcher = package::beside_program(package::program("gputw-mcp")).unwrap_or_default();
    let mut cx = Context {
        vault: &vault,
        web_vault: &web_vault,
        prober: &GpuTwProber,
        clock: &SystemClock,
        dir: &dir,
        legacy: &UserEnvironment,
        prompt: &mut prompt,
        connections: &list,
        client_env: &resolve::client_env,
        skill_bundle: &Bundle::beside_exe,
        in_temp: mcp_config::in_temporary_folder(&launcher),
        launcher,
    };
    run(args, &mut cx, &mut out, &mut err) as u8
}

#[cfg(test)]
mod tests {
    use super::testing::Harness;
    use super::Exit;

    #[test]
    fn secret_arguments_are_refused_without_echo() {
        let mut harness = Harness::create();
        let outcome = harness.run(&["key", "add", "x", "gputw_live_secret123"]);
        assert_eq!(outcome.exit, Exit::Usage);
        assert_eq!(outcome.json["schemaVersion"], 1);
        assert_eq!(outcome.json["error"]["code"], "usage");
        assert!(!outcome.stderr.contains("secret123"));
        assert!(!outcome.json.to_string().contains("secret123"));
    }

    #[test]
    fn stdio_and_unknown_options_are_usage_errors() {
        let mut harness = Harness::create();
        assert_eq!(harness.run(&["--stdio"]).exit, Exit::Usage);
        assert_eq!(harness.run(&["key", "list", "--bogus"]).exit, Exit::Usage);
        assert_eq!(harness.run(&["nothing"]).exit, Exit::Usage);
    }

    #[test]
    fn version_reports_the_package_version() {
        let outcome = Harness::create().run(&["--version"]);
        assert_eq!(outcome.exit, Exit::Success);
        assert_eq!(outcome.json["version"], env!("CARGO_PKG_VERSION"));
    }
}
