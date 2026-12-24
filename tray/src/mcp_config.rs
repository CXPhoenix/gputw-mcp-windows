//! Registration commands for MCP clients. They name a key; they never contain one.

use crate::keys::name::KeyName;
use serde_json::{json, Value};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

pub const SERVER_NAME: &str = "gputw";

pub fn launcher_args(key: Option<&KeyName>) -> Vec<String> {
    let mut args = vec!["--stdio".to_owned()];
    if let Some(name) = key {
        args.push("--key".to_owned());
        args.push(name.to_string());
    }
    args
}

/// An MCP client the launcher can write a registration for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Client {
    Codex,
    Claude,
    Agy,
    /// Any other client that reads an `mcpServers` JSON configuration.
    Json,
}

impl Client {
    pub const ALL: [Client; 4] = [Client::Codex, Client::Claude, Client::Agy, Client::Json];

    pub fn as_str(self) -> &'static str {
        match self {
            Client::Codex => "codex",
            Client::Claude => "claude",
            Client::Agy => "agy",
            Client::Json => "json",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|client| client.as_str() == text)
    }

    /// The text to copy: a command for PowerShell or a POSIX shell, or the JSON configuration.
    pub fn registration(self, launcher: &Path, key: Option<&KeyName>) -> String {
        let add = match self {
            Client::Codex => "codex mcp add",
            // Claude Code's default scope covers only the folder the command runs in.
            Client::Claude => "claude mcp add --scope user",
            Client::Agy => "agy mcp add",
            Client::Json => {
                return serde_json::to_string_pretty(&json_config(launcher, key))
                    .unwrap_or_default()
            }
        };
        shell_command(add, launcher, key)
    }
}

/// The single-quoted path keeps `$` and backticks literal.
/// PowerShell also ends a single-quoted string at the typographic quotes U+2018 to U+201B,
/// so each of those is doubled like `'`.
/// The separator is quoted too: when the client resolves to an npm `.ps1` shim, PowerShell
/// would consume a bare `--` as its own end-of-parameters marker.
#[cfg(windows)]
fn shell_command(add: &str, launcher: &Path, key: Option<&KeyName>) -> String {
    let path: String = launcher
        .display()
        .to_string()
        .chars()
        .flat_map(|c| {
            let doubled = matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}');
            std::iter::repeat_n(c, if doubled { 2 } else { 1 })
        })
        .collect();
    format!(
        "{add} {SERVER_NAME} '--' '{path}' {}",
        launcher_args(key).join(" ")
    )
}

/// Nothing is special inside single quotes, except the quote that ends them.
#[cfg(unix)]
fn shell_command(add: &str, launcher: &Path, key: Option<&KeyName>) -> String {
    let path = launcher.display().to_string().replace('\'', r"'\''");
    format!(
        "{add} {SERVER_NAME} -- '{path}' {}",
        launcher_args(key).join(" ")
    )
}

pub fn json_config(launcher: &Path, key: Option<&KeyName>) -> Value {
    json!({
        "mcpServers": {
            "gputw": {
                "command": launcher.display().to_string(),
                "args": launcher_args(key),
            }
        }
    })
}

/// Both paths should come from `normalize`, so that 8.3 names, `\\?\` prefixes and links
/// compare equal.
#[cfg(windows)]
pub fn is_temporary(path: &Path, temp_dirs: &[PathBuf]) -> bool {
    let path = path.to_string_lossy().to_lowercase();
    temp_dirs.iter().any(|dir| {
        let dir = dir.to_string_lossy().trim_end_matches('\\').to_lowercase();
        !dir.is_empty() && path.starts_with(&format!("{dir}\\"))
    })
}

#[cfg(unix)]
pub fn is_temporary(path: &Path, temp_dirs: &[PathBuf]) -> bool {
    temp_dirs.iter().any(|dir| path.starts_with(dir))
}

pub fn normalize(path: &Path) -> PathBuf {
    let resolved = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let text = resolved.to_string_lossy();
    PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(&text))
}

pub fn temp_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = ["TEMP", "TMP"]
        .into_iter()
        .filter_map(env::var_os)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .collect();
    dirs.push(env::temp_dir());
    #[cfg(unix)]
    dirs.extend(["/tmp", "/var/tmp"].map(PathBuf::from));
    dirs.into_iter().map(|dir| normalize(&dir)).collect()
}

/// True when the package runs from a temporary folder, such as a zip opened in Explorer.
pub fn in_temporary_folder(path: &Path) -> bool {
    is_temporary(&normalize(path), &temp_dirs())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn school() -> KeyName {
        KeyName::parse("school").unwrap()
    }

    #[cfg(windows)]
    #[test]
    fn codex_commands_name_the_key_but_never_contain_it() {
        let launcher = Path::new(r"C:\Tools\GPUtw-MCP\gputw-mcp.exe");
        assert_eq!(
            Client::Codex.registration(launcher, Some(&school())),
            r"codex mcp add gputw '--' 'C:\Tools\GPUtw-MCP\gputw-mcp.exe' --stdio --key school"
        );
        assert_eq!(
            Client::Codex.registration(launcher, None),
            r"codex mcp add gputw '--' 'C:\Tools\GPUtw-MCP\gputw-mcp.exe' --stdio"
        );
        assert_eq!(
            Client::Codex.registration(Path::new(r"C:\O'Neil\gputw-mcp.exe"), None),
            r"codex mcp add gputw '--' 'C:\O''Neil\gputw-mcp.exe' --stdio"
        );
        assert_eq!(
            Client::Codex.registration(
                Path::new("C:\\O\u{2019}Neil\u{2018}\u{201A}\u{201B}\\gputw-mcp.exe"),
                None
            ),
            "codex mcp add gputw '--' \
             'C:\\O\u{2019}\u{2019}Neil\u{2018}\u{2018}\u{201A}\u{201A}\u{201B}\u{201B}\\gputw-mcp.exe' \
             --stdio"
        );
    }

    #[cfg(windows)]
    #[test]
    fn every_client_has_its_own_registration() {
        let launcher = Path::new(r"C:\Tools\GPUtw-MCP\gputw-mcp.exe");
        assert_eq!(
            Client::Claude.registration(launcher, Some(&school())),
            r"claude mcp add --scope user gputw '--' 'C:\Tools\GPUtw-MCP\gputw-mcp.exe' --stdio --key school"
        );
        assert_eq!(
            Client::Agy.registration(launcher, Some(&school())),
            r"agy mcp add gputw '--' 'C:\Tools\GPUtw-MCP\gputw-mcp.exe' --stdio --key school"
        );
        let json: Value =
            serde_json::from_str(&Client::Json.registration(launcher, Some(&school()))).unwrap();
        assert_eq!(json, json_config(launcher, Some(&school())));
        for client in Client::ALL {
            assert_eq!(Client::parse(client.as_str()), Some(client));
        }
        assert_eq!(Client::parse("vim"), None);
    }

    #[test]
    fn json_configuration_lists_the_arguments() {
        let config = json_config(Path::new(r"C:\Tools\gputw-mcp.exe"), Some(&school()));
        assert_eq!(
            config["mcpServers"]["gputw"]["command"],
            r"C:\Tools\gputw-mcp.exe"
        );
        assert_eq!(
            config["mcpServers"]["gputw"]["args"],
            json!(["--stdio", "--key", "school"])
        );
    }

    #[cfg(windows)]
    #[test]
    fn temporary_folders_are_detected_case_insensitively() {
        let temp = [PathBuf::from(r"C:\Users\me\AppData\Local\Temp\")];
        assert!(is_temporary(
            Path::new(
                r"c:\users\ME\appdata\local\temp\Temp1_GPUtw-MCP.zip\GPUtw-MCP\gputw-mcp.exe"
            ),
            &temp
        ));
        assert!(!is_temporary(
            Path::new(r"C:\Tools\GPUtw-MCP\gputw-mcp.exe"),
            &temp
        ));
        assert!(!is_temporary(
            Path::new(r"C:\Users\me\AppData\Local\Temporary\x.exe"),
            &temp
        ));
    }

    #[cfg(unix)]
    #[test]
    fn commands_survive_a_posix_shell() {
        let launcher = Path::new("/opt/O'Neil $HOME/gputw-mcp");
        assert_eq!(
            Client::Claude.registration(launcher, Some(&school())),
            r"claude mcp add --scope user gputw -- '/opt/O'\''Neil $HOME/gputw-mcp' --stdio --key school"
        );
        let output = std::process::Command::new("sh")
            .arg("-c")
            .arg(format!(
                r#"codex() {{ printf '%s\n' "$@"; }}; {}"#,
                Client::Codex.registration(launcher, None)
            ))
            .output()
            .unwrap();
        assert_eq!(
            String::from_utf8(output.stdout).unwrap(),
            "mcp\nadd\ngputw\n--\n/opt/O'Neil $HOME/gputw-mcp\n--stdio\n"
        );
    }

    #[cfg(unix)]
    #[test]
    fn temporary_folders_are_detected() {
        let temp = [PathBuf::from("/tmp")];
        assert!(is_temporary(Path::new("/tmp/GPUtw-MCP/gputw-mcp"), &temp));
        assert!(!is_temporary(Path::new("/tmpfiles/gputw-mcp"), &temp));
        assert!(!is_temporary(Path::new("/home/me/gputw-mcp"), &temp));
    }
}
