# Linux and macOS: design

Decisions and reasons are in [ADR 0008](../../adr/0008-linux-and-macos-without-a-gui.md). This file is the contract between the launcher, the packaging and the documentation. Windows behaviour, file names and packages do not change.

## Targets

| Platform name | Rust target | Node.js archive | cloudflared asset |
| --- | --- | --- | --- |
| `linux-x64` | `x86_64-unknown-linux-musl` | `node-v<version>-linux-x64.tar.gz` | `cloudflared-linux-amd64` |
| `linux-arm64` | `aarch64-unknown-linux-musl` | `node-v<version>-linux-arm64.tar.gz` | `cloudflared-linux-arm64` |
| `macos-x64` | `x86_64-apple-darwin` | `node-v<version>-darwin-x64.tar.gz` | `cloudflared-darwin-amd64.tgz` |
| `macos-arm64` | `aarch64-apple-darwin` | `node-v<version>-darwin-arm64.tar.gz` | `cloudflared-darwin-arm64.tgz` |

Linux needs glibc 2.28 or later, because of Node.js 22. The launcher itself is static.

## Package

`GPUtw-MCP-<platform>.tar.gz` with one folder:

```
GPUtw-MCP/
  gputw-mcp            0755
  gputw-mcp-cli        symbolic link to gputw-mcp
  README*.md, LICENSE, upstream.json, assets/banner.png
  runtime/node         0755
  runtime/stdio.mjs
  skill/…              as on Windows
  licenses/…           as on Windows, with the crates of this target
```

The launcher finds `runtime` and `skill` next to its real path, so a link to it from `~/.local/bin` works.

## Pins

`upstream.json`: `node` keeps `version`, `sha256` (Windows `node.exe`) and `licenseSha256`, and gains `archives`, an object from platform name to the SHA-256 of the Node.js archive.

`cloudflared.json`:

```json
{
  "version": "2026.12.2",
  "files": {
    "windows-x64": { "size": 1, "sha256": "…" },
    "linux-x64": { "size": 1, "sha256": "…" },
    "linux-arm64": { "size": 1, "sha256": "…" },
    "macos-x64": { "size": 1, "sha256": "…", "program": { "size": 1, "sha256": "…" } },
    "macos-arm64": { "size": 1, "sha256": "…", "program": { "size": 1, "sha256": "…" } }
  }
}
```

`size` and `sha256` describe the download. The macOS download is an archive with one file, `cloudflared`, described by `program`. Hashes in this file are lowercase.

## Commands

| | Windows | Linux and macOS |
| --- | --- | --- |
| MCP server | `gputw-mcp.exe --stdio [--key <name>]` | `gputw-mcp --stdio [--key <name>]` |
| Commands | `gputw-mcp-cli.exe key …`, `skill …`, `web …`, `connections` | `gputw-mcp-cli key …`, … (`gputw-mcp key …` works too) |
| Manager window, notification-area icon, in-app update | yes | no |
| `--version`, `--check-updates` | yes | yes |
| `key import-env` | reads the Windows user variable | not available: there is no such store |

`gputw-mcp-cli key command [<name>] --client <client>` prints a command for a POSIX shell: `claude mcp add --scope user gputw -- '/path/gputw-mcp' --stdio --key school`.

Where Windows shows a notification (a rejected, expired or soon expiring key, a refused connection), the launcher writes a line to standard error.

A key prompt needs a terminal or `--stdin`; there is no masked window. Ctrl+C cancels it with exit code 6.

The language follows `LC_ALL`, `LC_MESSAGES`, then `LANG`; on macOS the preferred language when none of them names one. Traditional Chinese and English, as on Windows.

## Data

| | Linux | macOS |
| --- | --- | --- |
| Data folder (mode 0700) | `~/.local/share/gputw-mcp` | `~/Library/Application Support/GPUtw-MCP` |
| Keys | Secret Service, collection `default` | login keychain |

The data folder holds the same files as `%LOCALAPPDATA%\GPUtw-MCP` (`keys.json`, `web-access.json`, `web-access.log`, `skill-projects.json`, `cloudflared/`) and `run/` with the lock files.

When there is no key store, commands for keys and web access fail with the code `vault-unavailable`, and `--stdio` works with `GPUTW_API_KEY` from the MCP client.
