//! What the running web access process tells the manager, the CLI and the tray menu. It
//! never holds the secret part of the URL.
//!
//! The record lives in shared memory for the reason given in `connections`: a file could end
//! up in a copy that only a packaged client sees.

use super::settings::Mode;
use crate::instance;
use crate::keys::name::KeyName;
use crate::keys::secret::Secret;
use crate::shared_memory::{self, View};
use crate::win::Handle;
use std::io;
use std::sync::atomic::{fence, AtomicU16, AtomicU32, Ordering};

const TEXT_UNITS: usize = 512;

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

/// Odd while the text changes, so a reader notices and tries again.
#[repr(C)]
struct Record {
    sequence: AtomicU32,
    text: [AtomicU16; TEXT_UNITS],
}

// Atomics only.
unsafe impl shared_memory::Record for Record {}

fn section_name(suffix: &str) -> String {
    format!("Local\\GPUtwMcp.WebState{suffix}")
}

/// Published until it is dropped or the process ends. Only one process may have one.
pub struct Publisher {
    view: View<Record>,
    _section: Handle,
}

impl Publisher {
    pub fn new(suffix: &str, status: &Status) -> io::Result<Self> {
        let (section, view) = shared_memory::create(&section_name(suffix))?;
        let publisher = Self {
            view,
            _section: section,
        };
        publisher.publish(status);
        Ok(publisher)
    }

    /// Only one thread may call this at a time.
    pub fn publish(&self, status: &Status) {
        let record = self.view.record();
        // A reader can keep the section of an ended process alive with an odd number.
        let before = record.sequence.load(Ordering::Relaxed) & !1;
        record
            .sequence
            .store(before.wrapping_add(1), Ordering::Relaxed);
        fence(Ordering::Release);
        shared_memory::store_text(&record.text, &status.encode());
        record
            .sequence
            .store(before.wrapping_add(2), Ordering::Release);
    }
}

/// `None` when web access is not running.
pub fn current() -> Option<Status> {
    read(&instance::suffix().ok()?)
}

pub fn read(suffix: &str) -> Option<Status> {
    let view = shared_memory::open::<Record>(&section_name(suffix)).ok()?;
    let record = view.record();
    for _ in 0..1_000 {
        let before = record.sequence.load(Ordering::Acquire);
        if before != 0 && before.is_multiple_of(2) {
            let text = shared_memory::load_text(&record.text);
            fence(Ordering::Acquire);
            if record.sequence.load(Ordering::Relaxed) == before {
                return Status::decode(&text);
            }
        }
        std::thread::yield_now();
    }
    None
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
