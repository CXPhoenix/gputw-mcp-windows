//! Lists the running `--stdio` connections of this user. No secrets.

use crate::instance;
use crate::keys::name::KeyName;
use crate::keys::resolve::KeySource;
use std::io;

#[cfg(windows)]
#[path = "connections/windows.rs"]
mod system;
#[cfg(unix)]
#[path = "connections/unix.rs"]
mod system;

pub use system::Registration;
use system::{list_in, parent_process_name, register_in};
#[cfg(windows)]
pub use system::{process_liveness, Liveness};

const MAX_TEXT: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Connection {
    pub pid: u32,
    /// When it started, in the units of the system.
    pub created: u64,
    pub client: String,
    pub key: Option<KeyName>,
    pub source: KeySource,
}

impl Connection {
    /// When it started, in seconds since the Unix epoch.
    pub fn started_at(&self) -> u64 {
        system::unix_seconds(self.created)
    }

    /// From lines with the client, the key and the source.
    fn parse(pid: u32, created: u64, text: &str) -> Self {
        let mut lines = text.split('\n').map(sanitize);
        let mut line = || lines.next().unwrap_or_default();
        Self {
            pid,
            created,
            client: line(),
            key: KeyName::parse(&line()),
            source: KeySource::parse(&line()).unwrap_or(KeySource::Unset),
        }
    }
}

/// The text that `Connection::parse` reads.
fn describe(client: &str, key: Option<&KeyName>, source: KeySource) -> String {
    format!(
        "{}\n{}\n{}",
        sanitize(client),
        key.map_or("", KeyName::as_str),
        source.as_str()
    )
}

pub fn is_bidi_control(c: char) -> bool {
    matches!(
        c,
        '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
    )
}

pub fn sanitize(text: &str) -> String {
    text.chars()
        .filter(|&c| !c.is_control() && !is_bidi_control(c))
        .take(MAX_TEXT)
        .collect()
}

pub fn count_for(connections: &[Connection], name: &KeyName) -> usize {
    connections
        .iter()
        .filter(|connection| connection.key.as_ref() == Some(name))
        .count()
}

pub fn register(key: Option<&KeyName>, source: KeySource) -> io::Result<Registration> {
    let client = parent_process_name().unwrap_or_default();
    register_in(&instance::suffix()?, &client, key, source)
}

/// Lists this process as `client` instead of naming the program that started it.
pub fn register_as(
    client: &str,
    key: Option<&KeyName>,
    source: KeySource,
) -> io::Result<Registration> {
    register_in(&instance::suffix()?, client, key, source)
}

pub fn list() -> io::Result<Vec<Connection>> {
    list_in(&instance::suffix()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(text: &str) -> KeyName {
        KeyName::parse(text).unwrap()
    }

    #[test]
    fn published_text_is_sanitized() {
        assert_eq!(sanitize("co\u{202E}dex\n.exe\t"), "codex.exe");
        assert_eq!(sanitize(&"a".repeat(80)).len(), 64);
    }

    #[test]
    fn connections_are_counted_per_key() {
        let connection = |key: Option<&str>| Connection {
            pid: 1,
            created: 1,
            client: "codex.exe".into(),
            key: key.map(name),
            source: KeySource::Flag,
        };
        let all = [
            connection(Some("school")),
            connection(Some("school")),
            connection(None),
        ];
        assert_eq!(count_for(&all, &name("school")), 2);
        assert_eq!(count_for(&all, &name("lab")), 0);
    }

    #[test]
    fn registrations_are_listed_until_dropped() {
        let suffix = format!(".unit-{}", std::process::id());
        assert!(list_in(&suffix).unwrap().is_empty());
        let registration =
            register_in(&suffix, "codex.exe", Some(&name("school")), KeySource::Flag).unwrap();
        let listed = list_in(&suffix).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].pid, std::process::id());
        assert_eq!(listed[0].client, "codex.exe");
        assert!(!parent_process_name().unwrap_or_default().is_empty());
        assert_eq!(listed[0].key, Some(name("school")));
        assert_eq!(listed[0].source, KeySource::Flag);
        // Other test groups do not see it.
        assert!(list_in(&format!("{suffix}-other")).unwrap().is_empty());
        drop(registration);
        assert!(list_in(&suffix).unwrap().is_empty());
    }
}
