# Architecture

```text
MCP client ── stdio ── Rust launcher ── stdio ── Official GPUtw MCP
                            └── Windows tray and update notifications
```

The MCP client starts `gputw-mcp.exe --stdio`. The Rust launcher resolves the API key for the connection, starts the official GPUtw MCP server on the bundled Node.js runtime, and passes MCP messages between the two over stdio. The same launcher owns the notification-area icon for every client in the Windows session.

On [Linux and macOS](../guide/linux-macos) the launcher is the same program without the tray, GPUtw MCP Manager and in-app updates. What Windows shows as a notification about a key goes to standard error. The reasons are in [ADR 0008](https://github.com/CXPhoenix/gputw-mcp-windows/blob/main/docs/adr/0008-linux-and-macos-without-a-gui.md).

For [browser AI](../guide/web-access), `gputw-mcp.exe --web` takes the place of the MCP client:

```text
Browser AI ── HTTPS ── Cloudflare ── cloudflared ── HTTP ── Rust launcher ── stdio ── Official GPUtw MCP
```

All HTTP clients share one official server. The reasons for this design are in [ADR 0007](https://github.com/CXPhoenix/gputw-mcp-windows/blob/main/docs/adr/0007-web-access-over-secret-url.md).

## What this repository maintains {#what-this-repository-maintains}

This repository maintains the launcher and the packaging for Windows, Linux and macOS. GPUtw maintains the MCP tools and API behavior in its own repository.

[`upstream.json`](https://github.com/CXPhoenix/gputw-mcp-windows/blob/main/upstream.json) pins the upstream GitHub release tag, MCP npm version, source commits, and integrity checks used for the bundle. GitHub publishes the Skill repository release and npm publishes the MCP server, so the version numbers can advance independently.

See the [GPUtw MCP documentation](https://gputw.ai/zh-TW/docs/ai-assistant) for the MCP tools themselves.

## The package {#the-package}

The build produces `dist/GPUtw-MCP`, which contains `gputw-mcp.exe` and `gputw-mcp-cli.exe`, and `dist/GPUtw-MCP-windows-x64.zip`. The installer, `GPUtw-MCP-windows-x64-setup.exe`, holds the same files as the ZIP. The packages for Linux and macOS are `GPUtw-MCP-<platform>.tar.gz`, with the platforms `linux-x64`, `linux-arm64`, `macos-x64` and `macos-arm64`; they contain `gputw-mcp` and the link `gputw-mcp-cli`. Every package also contains:

- the official GPUtw MCP server and the Node.js runtime it uses,
- `skill\`, the Skill files pinned in `upstream.json`,
- `licenses\`, the licenses and notices for GPUtw MCP, Node.js, and bundled dependencies.
