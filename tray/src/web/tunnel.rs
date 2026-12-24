//! Starts cloudflared and reads its log.

use super::settings::{Mode, Protocol};
use crate::keys::secret::Secret;
use std::env;
use std::ffi::OsStr;
use std::path::Path;
use std::process::{Command, Stdio};

const TOKEN_VARIABLE: &str = "TUNNEL_TOKEN";
const TEMPORARY_DOMAIN: &str = ".trycloudflare.com";

pub struct Options<'a> {
    pub mode: Mode,
    pub port: u16,
    pub protocol: Protocol,
    /// Only for a fixed tunnel.
    pub token: Option<&'a Secret>,
    /// An empty configuration. Without it, cloudflared reads the user's own one, whose rules
    /// would silently replace the address of a temporary tunnel.
    pub config: &'a Path,
}

pub fn command(program: &Path, options: &Options) -> Command {
    let mut command = Command::new(program);
    command
        .arg("tunnel")
        .arg("--config")
        .arg(options.config)
        // `info` is needed for the address. `debug` would log every request with its URL.
        .args(["--no-autoupdate", "--loglevel", "info", "--protocol"])
        .arg(options.protocol.as_str());
    for (name, _) in env::vars_os() {
        if is_foreign(&name) {
            command.env_remove(name);
        }
    }
    match (options.mode, options.token) {
        (Mode::Fixed, Some(token)) => {
            // Other processes can read a command line.
            command.arg("run").env(TOKEN_VARIABLE, token.expose());
        }
        _ => {
            command
                .arg("--url")
                .arg(format!("http://127.0.0.1:{}", options.port));
        }
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    command
}

/// Variables that would change what cloudflared does, and keys it must not see.
fn is_foreign(name: &OsStr) -> bool {
    let name = name.to_string_lossy().to_ascii_uppercase();
    name.starts_with("TUNNEL_") || name.starts_with("GPUTW_") || name == "NO_AUTOUPDATE"
}

/// What a line of the log says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sign {
    /// The hostname of a temporary tunnel.
    Address(String),
    Connected,
    /// Cloudflare does not know the tunnel or its secret, or could not look it up just now.
    /// cloudflared itself would try forever.
    Rejected,
    /// cloudflared cannot read the token.
    Invalid,
}

pub fn read_sign(line: &str) -> Option<Sign> {
    if line.contains("Registered tunnel connection") {
        return Some(Sign::Connected);
    }
    if line.contains("Provided Tunnel token is not valid") {
        return Some(Sign::Invalid);
    }
    // One such line for each attempt.
    if line.contains("Register tunnel error")
        && (line.contains("Unauthorized") || line.contains("Failed to get tunnel"))
    {
        return Some(Sign::Rejected);
    }
    line.split_whitespace()
        .filter_map(|word| word.strip_prefix("https://"))
        .find(|host| is_temporary_host(host))
        .map(|host| Sign::Address(host.to_owned()))
}

fn is_temporary_host(host: &str) -> bool {
    // `api` is where cloudflared asks for a tunnel. It shows up in error messages.
    host.strip_suffix(TEMPORARY_DOMAIN).is_some_and(|name| {
        !name.is_empty()
            && name != "api"
            && name
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    })
}

#[cfg(test)]
mod tests {
    use super::super::secrets::testing::TOKEN;
    use super::*;

    fn arguments(command: &Command) -> Vec<String> {
        command
            .get_args()
            .map(|argument| argument.to_string_lossy().into_owned())
            .collect()
    }

    fn build(mode: Mode, token: Option<&Secret>) -> Command {
        command(
            Path::new("cloudflared.exe"),
            &Options {
                mode,
                port: 47_820,
                protocol: Protocol::Http2,
                token,
                config: Path::new("empty.yml"),
            },
        )
    }

    #[test]
    fn a_fixed_tunnel_gets_its_token_out_of_sight() {
        let token = Secret::new(TOKEN.into()).unwrap();
        let command = build(Mode::Fixed, Some(&token));
        let arguments = arguments(&command);
        assert_eq!(arguments.last().unwrap(), "run");
        assert!(arguments
            .windows(2)
            .any(|pair| pair == ["--protocol", "http2"]));
        assert!(!arguments
            .iter()
            .any(|argument| argument.contains(TOKEN) || argument == "--url"));
        assert!(command
            .get_envs()
            .any(|(name, value)| name == TOKEN_VARIABLE && value == Some(OsStr::new(TOKEN))));
    }

    #[test]
    fn a_temporary_tunnel_leads_to_the_local_port() {
        let command = build(Mode::Temporary, None);
        let arguments = arguments(&command);
        assert_eq!(
            arguments[arguments.len() - 2..],
            ["--url", "http://127.0.0.1:47820"]
        );
        assert!(!arguments.iter().any(|argument| argument == "run"));
    }

    #[test]
    fn inherited_settings_and_keys_are_removed() {
        for name in [
            "TUNNEL_TOKEN",
            "tunnel_url",
            "GPUTW_API_KEY",
            "NO_AUTOUPDATE",
        ] {
            assert!(is_foreign(OsStr::new(name)), "{name}");
        }
        for name in ["PATH", "HTTPS_PROXY", "MY_TUNNEL_NAME"] {
            assert!(!is_foreign(OsStr::new(name)), "{name}");
        }
    }

    #[test]
    fn log_lines_are_understood() {
        let time = "2026-12-24T01:02:03Z";
        for (line, expected) in [
            (
                format!("{time} INF |  https://calm-red-fox-1.trycloudflare.com        |"),
                Some(Sign::Address("calm-red-fox-1.trycloudflare.com".into())),
            ),
            (
                format!("{time} INF Registered tunnel connection connIndex=0 ip=198.41.200.1 protocol=quic"),
                Some(Sign::Connected),
            ),
            (
                format!("{time} ERR Register tunnel error from server side error=\"Unauthorized: Invalid tunnel secret\""),
                Some(Sign::Rejected),
            ),
            ("Provided Tunnel token is not valid.".into(), Some(Sign::Invalid)),
            (
                format!("{time} ERR Register tunnel error from server side error=\"Failed to get tunnel\" connIndex=0"),
                Some(Sign::Rejected),
            ),
            (format!("{time} ERR failed to serve incoming request error=\"Failed to get tunnel\""), None),
            (
                "failed to request quick Tunnel: Post \"https://api.trycloudflare.com/tunnel\": EOF".into(),
                None,
            ),
            (format!("{time} INF Requesting new quick Tunnel on https://api.trycloudflare.com"), None),
            (format!("{time} INF see https://trycloudflare.com and https://a.evil.test/.trycloudflare.com"), None),
        ] {
            assert_eq!(read_sign(&line), expected, "{line}");
        }
    }
}
