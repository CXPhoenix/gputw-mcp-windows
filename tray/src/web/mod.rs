//! Web access: the official MCP server behind a URL, for AI assistants that run in a browser
//! and can only be given an address (docs/adr/0007).
//!
//! `gputw-mcp.exe --web` runs it (`host`): a server on 127.0.0.1 (`server`) that passes MCP
//! messages on (`bridge`), and, unless it serves this computer only, a Cloudflare Tunnel
//! (`tunnel`). The manager and the CLI start and watch that process through `control`.

pub mod bridge;
pub mod cloudflared;
pub mod control;
pub mod host;
pub mod secrets;
pub mod server;
pub mod settings;
pub mod state;
pub mod tunnel;

/// What the connection list shows instead of the program that started web access.
pub const CLIENT_NAME: &str = "web-access";

/// Why web access ended or did not start. Also the exit code of `gputw-mcp.exe --web`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Ended {
    /// The user stopped it.
    Stopped = 0,
    /// Something Windows or this program could not do; the log says what.
    Failed = 1,
    AlreadyRunning = 10,
    PortInUse = 11,
    /// The API key it should use is missing or cannot be read.
    Key = 12,
    /// cloudflared has not been downloaded, or was changed.
    NoCloudflared = 13,
    NoToken = 14,
    NoHostname = 15,
    /// Cloudflare refused the tunnel token.
    TokenRejected = 16,
    /// cloudflared could not connect.
    NoConnection = 17,
    /// A temporary tunnel ended, and its URL with it.
    TemporaryEnded = 18,
    /// The official MCP server ended or did not start.
    Server = 19,
}

impl Ended {
    pub const ALL: [Ended; 12] = [
        Ended::Stopped,
        Ended::Failed,
        Ended::AlreadyRunning,
        Ended::PortInUse,
        Ended::Key,
        Ended::NoCloudflared,
        Ended::NoToken,
        Ended::NoHostname,
        Ended::TokenRejected,
        Ended::NoConnection,
        Ended::TemporaryEnded,
        Ended::Server,
    ];

    /// An unknown exit code means the process was ended from outside.
    pub fn from_code(code: u32) -> Self {
        Self::ALL
            .into_iter()
            .find(|ended| *ended as u32 == code)
            .unwrap_or(Ended::Failed)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Ended::Stopped => "stopped",
            Ended::Failed => "failed",
            Ended::AlreadyRunning => "already-running",
            Ended::PortInUse => "port-in-use",
            Ended::Key => "key-unavailable",
            Ended::NoCloudflared => "cloudflared-missing",
            Ended::NoToken => "token-missing",
            Ended::NoHostname => "hostname-missing",
            Ended::TokenRejected => "token-rejected",
            Ended::NoConnection => "no-connection",
            Ended::TemporaryEnded => "temporary-url-ended",
            Ended::Server => "mcp-server",
        }
    }

    pub fn message(self) -> &'static str {
        let text = crate::text::t();
        match self {
            Ended::Stopped => text.web_ended_stopped,
            Ended::Failed => text.web_ended_failed,
            Ended::AlreadyRunning => text.web_ended_already_running,
            Ended::PortInUse => text.web_ended_port_in_use,
            Ended::Key => text.web_ended_key,
            Ended::NoCloudflared => text.web_ended_no_cloudflared,
            Ended::NoToken => text.web_ended_no_token,
            Ended::NoHostname => text.web_ended_no_hostname,
            Ended::TokenRejected => text.web_ended_token_rejected,
            Ended::NoConnection => text.web_ended_no_connection,
            Ended::TemporaryEnded => text.web_ended_temporary,
            Ended::Server => text.web_ended_server,
        }
    }
}
