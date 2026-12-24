//! What the running web access process tells the manager, the CLI and the tray menu. It
//! never holds the secret part of the URL.

use super::settings::Mode;
use crate::instance;
use crate::keys::name::KeyName;
use crate::keys::secret::Secret;
use crate::text::{fill, t};

#[cfg(windows)]
#[path = "state/windows.rs"]
mod system;
#[cfg(unix)]
#[path = "state/unix.rs"]
mod system;

pub use system::{read, Publisher};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// The MCP server or cloudflared is starting, or a fixed tunnel is reconnecting.
    Starting,
    /// The tunnel is connected, but its URL did not answer yet. New addresses can take
    /// minutes to become known.
    Checking,
    Ready,
}

impl Phase {
    const ALL: [Phase; 3] = [Phase::Starting, Phase::Checking, Phase::Ready];

    pub fn as_str(self) -> &'static str {
        match self {
            Phase::Starting => "starting",
            Phase::Checking => "checking",
            Phase::Ready => "ready",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    pub phase: Phase,
    pub mode: Mode,
    /// The local port in use, which can differ from the one in the settings.
    pub port: u16,
    pub key: Option<KeyName>,
    /// The start of the URL, such as `https://mcp.example.com`, once it is known.
    pub origin: Option<String>,
}

impl Status {
    /// The address to give to the AI assistant. No trailing slash: Claude removes it.
    pub fn url(&self, secret: &Secret) -> Option<String> {
        let origin = self.origin.as_ref()?;
        Some(format!("{origin}/mcp/{}", secret.expose()))
    }

    /// The URL with all but the end of its secret hidden.
    pub fn masked_url(&self, secret: &Secret) -> Option<String> {
        let origin = self.origin.as_ref()?;
        Some(format!("{origin}/mcp/…{}", secret.tail()))
    }

    fn encode(&self) -> String {
        [
            self.phase.as_str(),
            self.mode.as_str(),
            &self.port.to_string(),
            self.key.as_ref().map_or("", KeyName::as_str),
            self.origin.as_deref().unwrap_or(""),
        ]
        .join("\n")
    }

    fn decode(text: &str) -> Option<Self> {
        let mut lines = text.split('\n');
        let mut line = || lines.next();
        let phase = line()?;
        Some(Self {
            phase: Phase::ALL
                .into_iter()
                .find(|known| known.as_str() == phase)?,
            mode: Mode::parse(line()?)?,
            port: line()?.parse().ok()?,
            key: KeyName::parse(line()?),
            origin: line()
                .filter(|origin| !origin.is_empty())
                .map(str::to_owned),
        })
    }
}

/// What the user has to enter as the service of the hostname in Cloudflare.
pub fn service(port: u16) -> String {
    format!("http://127.0.0.1:{port}")
}

/// The state in a sentence.
pub fn status_text(status: Option<&Status>) -> String {
    let text = t();
    let Some(status) = status else {
        return text.web_status_off.to_owned();
    };
    match (status.phase, status.mode) {
        (Phase::Starting, _) => text.web_status_starting.to_owned(),
        (Phase::Checking, Mode::Fixed) => fill(
            text.web_status_checking_fixed,
            &[("service", &service(status.port))],
        ),
        (Phase::Checking, _) => text.web_status_checking_temporary.to_owned(),
        (Phase::Ready, Mode::Local) => text.web_status_ready_local.to_owned(),
        (Phase::Ready, _) => text.web_status_ready.to_owned(),
    }
}

/// `None` when web access is not running.
pub fn current() -> Option<Status> {
    read(&instance::suffix().ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(phase: Phase, origin: Option<&str>) -> Status {
        Status {
            phase,
            mode: Mode::Temporary,
            port: 47_820,
            key: KeyName::parse("school"),
            origin: origin.map(str::to_owned),
        }
    }

    #[test]
    fn a_status_is_readable_while_it_is_published() {
        let suffix = format!(".unit-{}-state", std::process::id());
        assert_eq!(read(&suffix), None);
        let first = status(Phase::Starting, None);
        let publisher = Publisher::new(&suffix, &first).unwrap();
        assert_eq!(read(&suffix), Some(first));
        let second = status(Phase::Ready, Some("https://a-b.trycloudflare.com"));
        publisher.publish(&second);
        assert_eq!(read(&suffix), Some(second));
        drop(publisher);
        assert_eq!(read(&suffix), None);
    }

    #[test]
    fn readers_never_see_half_a_status() {
        let suffix = format!(".unit-{}-torn", std::process::id());
        let short = status(Phase::Starting, None);
        let long = status(Phase::Ready, Some(&format!("https://{}", "x".repeat(300))));
        let publisher = Publisher::new(&suffix, &short).unwrap();
        std::thread::scope(|scope| {
            let writer = scope.spawn(|| {
                for _ in 0..2_000 {
                    publisher.publish(&long);
                    publisher.publish(&short);
                }
            });
            while !writer.is_finished() {
                if let Some(seen) = read(&suffix) {
                    assert!(seen == short || seen == long, "{seen:?}");
                }
            }
        });
    }

    #[test]
    fn the_masked_url_shows_only_the_end_of_the_secret() {
        let secret = Secret::new("abcdefghijkl1234".into()).unwrap();
        let ready = status(Phase::Ready, Some("https://mcp.example.com"));
        assert_eq!(
            ready.url(&secret).unwrap(),
            "https://mcp.example.com/mcp/abcdefghijkl1234"
        );
        assert_eq!(
            ready.masked_url(&secret).unwrap(),
            "https://mcp.example.com/mcp/…1234"
        );
        assert_eq!(status(Phase::Starting, None).url(&secret), None);
    }
}
