use crate::http;
use serde_json::{json, Value};
use std::env;
use std::fmt;
use std::fs;
use std::io::{self, Read};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// The upstream GPUtw releases this package bundles.
pub const RELEASE_URL: &str = "https://github.com/GPUtw-ai/GPUtw-Skill/releases";
/// This launcher's own latest release, with its installer and ZIP.
pub const DOWNLOAD_URL: &str = "https://github.com/CXPhoenix/gputw-mcp-windows/releases/latest";
/// The version of this launcher, as shown to the user.
pub const APP_VERSION: &str = match option_env!("GPUTW_TEST_VERSION") {
    Some(version) if cfg!(feature = "update-test") => version,
    _ => env!("CARGO_PKG_VERSION"),
};
pub const TIMER_INTERVAL_MS: u32 = 60 * 60 * 1_000;
const CACHE_INTERVAL: u64 = 24 * 60 * 60;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Version(u32, u32, u32);

impl Version {
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.strip_prefix('v').unwrap_or(text);
        let (version, build) = text.split_once('+').unwrap_or((text, ""));
        if text.contains('+')
            && build.split('.').any(|part| {
                part.is_empty()
                    || !part
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
            })
        {
            return None;
        }

        let mut components = version.split('.');
        let mut parse_component = || {
            let component = components.next()?;
            if component.is_empty()
                || (component.len() > 1 && component.starts_with('0'))
                || !component.bytes().all(|byte| byte.is_ascii_digit())
            {
                return None;
            }
            component.parse::<u32>().ok()
        };
        let version = Self(parse_component()?, parse_component()?, parse_component()?);
        components.next().is_none().then_some(version)
    }
}

impl fmt::Display for Version {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(output, "{}.{}.{}", self.0, self.1, self.2)
    }
}

pub struct Source {
    pub current: Version,
    pub latest: io::Result<Version>,
}

impl Source {
    pub fn available(&self) -> Option<Version> {
        self.latest
            .as_ref()
            .ok()
            .copied()
            .filter(|&version| version > self.current)
    }

    fn status(&self, prefix: &str) -> Value {
        let label = |version| format!("{prefix}{version}");
        match &self.latest {
            Ok(version) => json!({
                "bundled": label(self.current),
                "latest": label(*version),
                "updateAvailable": self.available().is_some()
            }),
            Err(error) => json!({
                "bundled": label(self.current),
                "error": error.to_string()
            }),
        }
    }
}

pub struct Report {
    /// This launcher itself. `repo` and `mcp` are the upstream GPUtw releases it bundles.
    pub app: Source,
    pub repo: Source,
    pub mcp: Source,
}

impl Report {
    pub fn is_complete(&self) -> bool {
        self.app.latest.is_ok() && self.repo.latest.is_ok() && self.mcp.latest.is_ok()
    }

    pub fn to_json(&self) -> Value {
        json!({
            "app": self.app.status("v"),
            "github": self.repo.status("v"),
            "npm": self.mcp.status("")
        })
    }
}

pub fn check() -> io::Result<Report> {
    let app = app_version()?;
    let pinned = parse_json(include_bytes!("../../upstream.json"))?;
    let repo = version_field(&pinned, "repoTag")?;
    let mcp = version_field(&pinned, "mcpVersion")?;
    Ok(Report {
        app: Source {
            current: app,
            latest: latest_app(),
        },
        repo: Source {
            current: repo,
            latest: latest(
                "api.github.com",
                "/repos/GPUtw-ai/GPUtw-Skill/releases/latest",
                "tag_name",
            ),
        },
        mcp: Source {
            current: mcp,
            latest: latest(
                "registry.npmjs.org",
                "/@gputw%2fmcp-server/latest",
                "version",
            ),
        },
    })
}

/// The latest published version of this launcher.
pub fn latest_app() -> io::Result<Version> {
    #[cfg(feature = "update-test")]
    return crate::update::test_source::latest();
    #[cfg(not(feature = "update-test"))]
    latest(
        "api.github.com",
        "/repos/CXPhoenix/gputw-mcp-windows/releases/latest",
        "tag_name",
    )
}

fn latest(host: &str, path: &str, field: &str) -> io::Result<Version> {
    let response = get_json(host, path)?;
    if response["draft"].as_bool() == Some(true) || response["prerelease"].as_bool() == Some(true) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Not a stable release",
        ));
    }
    version_field(&response, field)
}

/// A newer version of this launcher, for the manager window. Uses today's check if there was
/// one. Otherwise it asks only for this launcher and leaves the daily check to the tray.
pub fn newer_app() -> Option<Version> {
    let mut cache = Cache::load();
    if cache.is_due() {
        if let Ok(latest) = latest_app() {
            // The tray may have recorded its own check in the meantime.
            cache = Cache::load();
            cache.app_latest = Some(latest);
            cache.save();
        }
    }
    cache.known_app_update()
}

pub fn app_version() -> io::Result<Version> {
    Version::parse(APP_VERSION)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Not a stable launcher version"))
}

fn version_field(object: &Value, field: &str) -> io::Result<Version> {
    object[field]
        .as_str()
        .and_then(Version::parse)
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Missing or invalid stable version ({field})"),
            )
        })
}

fn parse_json(bytes: &[u8]) -> io::Result<Value> {
    serde_json::from_slice(bytes).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

fn get_json(host: &str, path: &str) -> io::Result<Value> {
    let response = http::get(host, path, None)?;
    if response.status != 200 {
        return Err(io::Error::other(format!("HTTP {}", response.status)));
    }
    parse_json(&response.body)
}

#[derive(Default)]
pub struct Cache {
    last_attempt: Option<u64>,
    /// The launcher release the last successful check found.
    app_latest: Option<Version>,
    app_notified: Option<Version>,
    repo_notified: Option<Version>,
    mcp_notified: Option<Version>,
}

impl Cache {
    pub fn load() -> Self {
        let json = cache_path()
            .and_then(|file| fs::File::open(file).ok())
            .and_then(|file| {
                let mut bytes = Vec::new();
                file.take(1024).read_to_end(&mut bytes).ok()?;
                parse_json(&bytes).ok()
            })
            .unwrap_or_default();
        Self {
            last_attempt: json["lastAttempt"].as_u64(),
            app_latest: version_field(&json, "appLatest").ok(),
            app_notified: version_field(&json, "appNotified").ok(),
            repo_notified: version_field(&json, "repoNotified").ok(),
            mcp_notified: version_field(&json, "mcpNotified").ok(),
        }
    }

    pub fn is_due(&self) -> bool {
        is_due(self.last_attempt, now())
    }

    pub fn newly_available(&self, report: &Report) -> bool {
        let new_since = |available: Option<Version>, last: Option<Version>| {
            available.is_some_and(|version| last.is_none_or(|old| version > old))
        };
        new_since(report.app.available(), self.app_notified)
            || new_since(report.repo.available(), self.repo_notified)
            || new_since(report.mcp.available(), self.mcp_notified)
    }

    /// A newer launcher that the last successful check found, possibly in an earlier
    /// connection. It lets the menu keep offering the download after the notification is gone.
    pub fn known_app_update(&self) -> Option<Version> {
        let current = app_version().ok()?;
        self.app_latest.filter(|&version| version > current)
    }

    /// Saves a check. `notified` is whether the user was shown its report.
    pub fn record(&mut self, report: Option<&Report>, notified: bool) {
        self.last_attempt = Some(now());
        self.note(report, notified);
        self.save();
    }

    fn note(&mut self, report: Option<&Report>, notified: bool) {
        let Some(report) = report else {
            return;
        };
        if let Ok(latest) = report.app.latest {
            self.app_latest = Some(latest);
        }
        if notified {
            self.app_notified = self.app_notified.max(report.app.available());
            self.repo_notified = self.repo_notified.max(report.repo.available());
            self.mcp_notified = self.mcp_notified.max(report.mcp.available());
        }
    }

    fn save(&self) {
        let Some(path) = cache_path() else {
            return;
        };
        let Some(directory) = path.parent() else {
            return;
        };
        if fs::create_dir_all(directory).is_err() {
            return;
        }
        let content = json!({
            "lastAttempt": self.last_attempt,
            "appLatest": self.app_latest.map(|value| value.to_string()),
            "appNotified": self.app_notified.map(|value| value.to_string()),
            "repoNotified": self.repo_notified.map(|value| value.to_string()),
            "mcpNotified": self.mcp_notified.map(|value| value.to_string()),
        });
        let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
        if fs::write(&temporary, content.to_string()).is_ok()
            && fs::rename(&temporary, path).is_err()
        {
            let _ = fs::remove_file(temporary);
        }
    }
}

fn cache_path() -> Option<PathBuf> {
    // Named test groups should not affect or reuse the interactive user's notification history.
    if !automatic_checks_enabled() {
        return None;
    }
    env::var_os("LOCALAPPDATA")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .map(|path| path.join("GPUtw-MCP").join("upstream-updates.json"))
}

pub fn automatic_checks_enabled() -> bool {
    env::var_os("GPUTW_MCP_INSTANCE").is_none_or(|value| value.is_empty())
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn is_due(last_attempt: Option<u64>, now: u64) -> bool {
    last_attempt.is_none_or(|last| now < last || now - last >= CACHE_INTERVAL)
}

#[cfg(test)]
mod tests {
    use super::{app_version, is_due, Cache, Report, Source, Version};
    use std::io;

    #[test]
    fn stable_versions_compare_numerically() {
        assert!(Version::parse("v1.10.0") > Version::parse("1.9.9"));
        assert_eq!(Version::parse("v1.0.0"), Version::parse("1.0.0+build.1"));
    }

    #[test]
    fn prerelease_and_malformed_versions_are_ignored() {
        for value in ["v1.3.0-rc.1", "1.02.0", "1.2", "1.2.3.4", "1.2.3+", ""] {
            assert!(Version::parse(value).is_none(), "{value}");
        }
    }

    #[test]
    fn daily_schedule_recovers_from_clock_corrections() {
        assert!(is_due(None, 100));
        assert!(!is_due(Some(100), 100 + 86_399));
        assert!(is_due(Some(100), 100 + 86_400));
        assert!(is_due(Some(101), 100));
    }

    #[test]
    fn one_source_can_notify_when_the_other_is_unavailable() {
        let report = Report {
            app: Source {
                current: Version(0, 5, 1),
                latest: Ok(Version(0, 5, 1)),
            },
            repo: Source {
                current: Version(1, 3, 0),
                latest: Err(io::Error::other("GitHub unavailable")),
            },
            mcp: Source {
                current: Version(1, 2, 0),
                latest: Ok(Version(1, 3, 0)),
            },
        };
        assert!(!report.is_complete());
        assert!(Cache::default().newly_available(&report));
        assert!(!Cache {
            mcp_notified: Some(Version(1, 3, 0)),
            ..Cache::default()
        }
        .newly_available(&report));
        assert_eq!(report.to_json()["npm"]["updateAvailable"], true);
        assert_eq!(report.to_json()["github"]["error"], "GitHub unavailable");
    }

    #[test]
    fn a_new_launcher_release_notifies_once_and_stays_known() {
        let current = app_version().unwrap();
        let newer = Version(current.0, current.1, current.2 + 1);
        let report = |latest| Report {
            app: Source { current, latest },
            repo: Source {
                current: Version(1, 3, 0),
                latest: Ok(Version(1, 3, 0)),
            },
            mcp: Source {
                current: Version(1, 2, 0),
                latest: Ok(Version(1, 2, 0)),
            },
        };
        let offline = report(Err(io::Error::other("offline")));
        let withdrawn = report(Ok(current));
        let report = report(Ok(newer));
        assert!(report.is_complete());
        assert_eq!(report.to_json()["app"]["updateAvailable"], true);
        let mut cache = Cache::default();
        assert_eq!(cache.known_app_update(), None);

        // The balloon could not be shown: offer the version, and notify at the next check.
        cache.note(Some(&report), false);
        assert_eq!(cache.known_app_update(), Some(newer));
        assert!(cache.newly_available(&report));

        cache.note(Some(&report), true);
        assert!(!cache.newly_available(&report));
        cache.note(Some(&offline), false);
        cache.note(None, false);
        assert_eq!(cache.known_app_update(), Some(newer));

        // A withdrawn release, or having installed the new one, ends the offer.
        cache.note(Some(&withdrawn), false);
        assert_eq!(cache.known_app_update(), None);
    }
}
