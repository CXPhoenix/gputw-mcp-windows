//! The user's choices for web access, in `web-access.json`. No secrets.

use crate::data::DataDir;
use crate::keys::name::KeyName;
use serde_json::{json, Value};
use std::io;

const FILE: &str = "web-access.json";
/// Not in the range Windows hands out by itself, so it is usually free.
pub const DEFAULT_PORT: u16 = 47_820;
const LOWEST_PORT: u16 = 1_024;

/// How others reach the local server.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// Only this computer, or the user's own reverse proxy on it.
    Local,
    /// A free Cloudflare tunnel, with another address every time.
    #[default]
    Temporary,
    /// The user's own Cloudflare tunnel, with a fixed address.
    Fixed,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::Temporary, Mode::Fixed, Mode::Local];

    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Local => "local",
            Mode::Temporary => "temporary",
            Mode::Fixed => "fixed",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| mode.as_str() == text)
    }

    pub fn needs_tunnel(self) -> bool {
        self != Mode::Local
    }
}

/// How cloudflared connects to Cloudflare: its `--protocol` values.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Protocol {
    /// QUIC, and HTTP/2 where the network blocks it.
    #[default]
    Auto,
    Quic,
    Http2,
}

impl Protocol {
    pub const ALL: [Protocol; 3] = [Protocol::Auto, Protocol::Quic, Protocol::Http2];

    pub fn as_str(self) -> &'static str {
        match self {
            Protocol::Auto => "auto",
            Protocol::Quic => "quic",
            Protocol::Http2 => "http2",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|protocol| protocol.as_str() == text)
    }
}

/// What browser AI may do with `customImage`, which runs any program in the user's account.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CustomImages {
    #[default]
    Disabled,
    /// Only for new instances.
    CreateOnly,
    /// Also in place of the image of an existing instance, which erases its `/workspace`.
    CreateAndSwitch,
}

impl CustomImages {
    pub const ALL: [CustomImages; 3] = [
        CustomImages::Disabled,
        CustomImages::CreateOnly,
        CustomImages::CreateAndSwitch,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            CustomImages::Disabled => "disabled",
            CustomImages::CreateOnly => "create-only",
            CustomImages::CreateAndSwitch => "create-and-switch",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|choice| choice.as_str() == text)
    }

    /// Whether `tool` may get a custom image. Never for a tool that nobody has checked.
    pub fn allow(self, tool: &str) -> bool {
        match tool {
            "create-instance" => self != CustomImages::Disabled,
            "switch-instance-image" => self == CustomImages::CreateAndSwitch,
            _ => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub mode: Mode,
    pub port: u16,
    /// `None` uses the default key.
    pub key: Option<KeyName>,
    pub protocol: Protocol,
    /// The public hostname of the user's own tunnel.
    pub hostname: Option<String>,
    pub custom_images: CustomImages,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mode: Mode::default(),
            port: DEFAULT_PORT,
            key: None,
            protocol: Protocol::default(),
            hostname: None,
            custom_images: CustomImages::default(),
        }
    }
}

impl Settings {
    /// Anything missing or invalid falls back to its default, except the key: another key
    /// could have more permissions than the one the user chose.
    pub fn load(dir: &DataDir) -> io::Result<Self> {
        let stored = dir.read_json(FILE);
        if stored.is_none() && dir.root().join(FILE).exists() {
            return Err(io::Error::other("web-access.json cannot be read"));
        }
        Self::from_json(&stored.unwrap_or_default())
            .ok_or_else(|| io::Error::other("web-access.json names an invalid key"))
    }

    fn from_json(value: &Value) -> Option<Self> {
        let text = |field: &str| value[field].as_str();
        Some(Self {
            mode: text("mode").and_then(Mode::parse).unwrap_or_default(),
            port: value["port"]
                .as_u64()
                .and_then(|port| u16::try_from(port).ok())
                .filter(|&port| port >= LOWEST_PORT)
                .unwrap_or(DEFAULT_PORT),
            key: match &value["key"] {
                Value::Null => None,
                name => Some(KeyName::parse(name.as_str()?)?),
            },
            protocol: text("protocol")
                .and_then(Protocol::parse)
                .unwrap_or_default(),
            hostname: text("hostname").and_then(parse_hostname),
            custom_images: text("customImages")
                .and_then(CustomImages::parse)
                .unwrap_or_default(),
        })
    }

    pub fn save(&self, dir: &DataDir) -> io::Result<()> {
        dir.write_json(FILE, &self.to_json())
    }

    /// Follows a key that got another name. Does nothing when web access uses another key.
    pub fn rename_key(dir: &DataDir, old: &KeyName, new: &KeyName) -> io::Result<()> {
        let mut settings = Self::load(dir)?;
        if settings.key.as_ref() != Some(old) {
            return Ok(());
        }
        settings.key = Some(new.clone());
        settings.save(dir)
    }

    pub fn to_json(&self) -> Value {
        json!({
            "mode": self.mode.as_str(),
            "port": self.port,
            "key": self.key.as_ref().map(KeyName::as_str),
            "protocol": self.protocol.as_str(),
            "hostname": self.hostname,
            "customImages": self.custom_images.as_str(),
        })
    }
}

pub fn parse_port(text: &str) -> Option<u16> {
    let text = text.trim();
    let digits = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    digits
        .then(|| text.parse().ok())
        .flatten()
        .filter(|&port| port >= LOWEST_PORT)
}

/// The hostname in what people paste: `mcp.example.com`, or a whole `https://` address.
pub fn parse_hostname(text: &str) -> Option<String> {
    let text = text.trim().to_ascii_lowercase();
    let rest = text.strip_prefix("https://").unwrap_or(&text);
    let host = rest.split(['/', '?', '#']).next()?;
    let host = host.strip_suffix(":443").unwrap_or(host);
    let label = |label: &str| {
        (1..=63).contains(&label.len())
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    };
    // The last label of an IP address is a number. Cloudflare serves names only.
    let named = host
        .rsplit('.')
        .next()
        .is_some_and(|last| !last.bytes().all(|byte| byte.is_ascii_digit()));
    (host.len() <= 253 && host.contains('.') && named && host.split('.').all(label))
        .then(|| host.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::TestDir;

    #[test]
    fn settings_round_trip() {
        let test = TestDir::create();
        assert_eq!(Settings::load(&test.dir).unwrap(), Settings::default());
        let settings = Settings {
            mode: Mode::Fixed,
            port: 50_000,
            key: KeyName::parse("school"),
            protocol: Protocol::Http2,
            hostname: Some("mcp.example.com".into()),
            custom_images: CustomImages::CreateOnly,
        };
        settings.save(&test.dir).unwrap();
        assert_eq!(Settings::load(&test.dir).unwrap(), settings);
    }

    #[test]
    fn invalid_fields_fall_back_but_never_to_another_key() {
        let odd = json!({"mode": "x", "port": 80, "protocol": 3, "hostname": "a b",
            "customImages": true});
        assert_eq!(Settings::from_json(&odd), Some(Settings::default()));
        for key in [json!("Not A Key"), json!(5)] {
            assert_eq!(Settings::from_json(&json!({ "key": key })), None);
        }
        let test = TestDir::create();
        std::fs::create_dir_all(test.dir.root()).unwrap();
        std::fs::write(test.dir.root().join(FILE), "{broken").unwrap();
        assert!(Settings::load(&test.dir).is_err());
    }

    #[test]
    fn custom_images_stay_off_until_they_are_chosen() {
        // What version 0.6.1 saved.
        let old = json!({"mode": "local", "port": 47820, "key": null, "protocol": "auto",
            "hostname": null});
        let settings = Settings::from_json(&old).unwrap();
        assert_eq!(settings.custom_images, CustomImages::Disabled);
        let allowed = |choice: CustomImages| {
            ["create-instance", "switch-instance-image", "new-tool"].map(|tool| choice.allow(tool))
        };
        assert_eq!(allowed(CustomImages::Disabled), [false, false, false]);
        assert_eq!(allowed(CustomImages::CreateOnly), [true, false, false]);
        assert_eq!(allowed(CustomImages::CreateAndSwitch), [true, true, false]);
    }

    #[test]
    fn hostnames_are_taken_from_pasted_addresses() {
        for text in [
            "mcp.example.com",
            " MCP.example.com ",
            "https://mcp.example.com",
            "https://mcp.example.com:443/mcp/abc?x#y",
        ] {
            assert_eq!(
                parse_hostname(text).as_deref(),
                Some("mcp.example.com"),
                "{text}"
            );
        }
        for text in [
            "",
            "localhost",
            "http://mcp.example.com",
            "mcp.example.com:8443",
            "127.0.0.1",
            "-a.example.com",
            "a..com",
            "user@example.com",
            "例.example.com",
            "[::1]",
        ] {
            assert_eq!(parse_hostname(text), None, "{text}");
        }
    }

    #[test]
    fn ports_must_be_unprivileged_numbers() {
        assert_eq!(parse_port(" 47820 "), Some(47_820));
        for text in ["", "80", "65536", "+5000", "5e3"] {
            assert_eq!(parse_port(text), None, "{text}");
        }
    }
}
