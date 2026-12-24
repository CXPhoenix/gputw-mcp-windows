[![GPUtw MCP for Windows banner](assets/banner.png)](#quick-start)

# GPUtw MCP for Windows

**English** · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · [한국어](README.ko.md)

[![Windows x64](https://img.shields.io/badge/Windows-x64-1769e0?style=flat-square)](#quick-start)
[![Rust MSVC](https://img.shields.io/badge/Rust-MSVC-d04a22?style=flat-square&logo=rust&logoColor=white)](https://cxphoenix.github.io/gputw-mcp-windows/reference/build-and-test)
[![MCP stdio](https://img.shields.io/badge/MCP-stdio-147d85?style=flat-square)](https://cxphoenix.github.io/gputw-mcp-windows/reference/architecture)
[![GPUtw upstream](https://img.shields.io/badge/Upstream-GPUtw-2555b3?style=flat-square)](https://github.com/GPUtw-ai/GPUtw-Skill/releases)

A portable Windows launcher for the official GPUtw MCP server. The Rust launcher starts the server when an MCP client connects and gives you one notification-area icon to see its status, stop it, and check for updates. The package includes the official server and the Node.js runtime it uses. It also runs on [Linux and macOS](#linux-and-macos), managed from the command line.

> [!IMPORTANT]
> **Unofficial application.** This project is not made, endorsed or supported by GPUtw. It only packages the official GPUtw MCP server for Windows, Linux and macOS. For problems with the GPUtw platform or the MCP server itself, contact GPUtw.

## Quick start

1. Download `GPUtw-MCP-windows-x64-setup.exe` from the [latest release](https://github.com/CXPhoenix/gputw-mcp-windows/releases/latest) and run it. It installs to `%LOCALAPPDATA%\Programs\GPUtw-MCP` for your Windows account, without administrator rights. To use the portable version instead, extract `GPUtw-MCP-windows-x64.zip` and keep the entire `GPUtw-MCP` folder together.
2. Open PowerShell in that folder and register the launcher with your AI tool.

   Codex:

   ```powershell
   codex mcp add gputw '--' (Join-Path $PWD 'gputw-mcp.exe') --stdio
   ```

   Claude Code:

   ```powershell
   claude mcp add --scope user gputw '--' (Join-Path $PWD 'gputw-mcp.exe') --stdio
   ```

   Antigravity CLI (`agy`):

   ```powershell
   agy mcp add gputw '--' (Join-Path $PWD 'gputw-mcp.exe') --stdio
   ```

3. Restart the AI tool and ask it to query the public GPU catalog with `list-gpus`. For another stdio MCP client, use the absolute path to `gputw-mcp.exe` as the command and `--stdio` as its argument.

### Linux and macOS

There are packages for Linux (x64 and arm64, glibc 2.28 or later) and macOS (Intel and Apple silicon). They have local connections, named keys, the GPUtw Skill and web access, but no notification-area icon, GPUtw MCP Manager or in-app updates. Install them from a terminal: see [Linux and macOS](https://cxphoenix.github.io/gputw-mcp-windows/guide/linux-macos).

## Documentation

The full documentation, with screenshots of the app, lives at **[https://cxphoenix.github.io/gputw-mcp-windows/](https://cxphoenix.github.io/gputw-mcp-windows/)**. Every page can be downloaded as Markdown or PDF, and the **Download** menu has the whole documentation in one file.

- [Quick start](https://cxphoenix.github.io/gputw-mcp-windows/guide/getting-started)
- [Linux and macOS](https://cxphoenix.github.io/gputw-mcp-windows/guide/linux-macos)
- [API keys](https://cxphoenix.github.io/gputw-mcp-windows/guide/api-keys)
- [GPUtw Skill](https://cxphoenix.github.io/gputw-mcp-windows/guide/skill)
- [Browser AI (MCP URL)](https://cxphoenix.github.io/gputw-mcp-windows/guide/web-access)
- [Notification area](https://cxphoenix.github.io/gputw-mcp-windows/guide/notification-area)
- [Security notes](https://cxphoenix.github.io/gputw-mcp-windows/guide/security)
- [Command line](https://cxphoenix.github.io/gputw-mcp-windows/reference/cli)
- [Architecture](https://cxphoenix.github.io/gputw-mcp-windows/reference/architecture)
- [Upstream updates](https://cxphoenix.github.io/gputw-mcp-windows/reference/upstream-updates)
- [Build and test](https://cxphoenix.github.io/gputw-mcp-windows/reference/build-and-test)
- [Changelog](https://cxphoenix.github.io/gputw-mcp-windows/changelog)

## License and attribution

The distribution includes the licenses and notices for GPUtw MCP, Node.js, and bundled dependencies in `licenses/`. The launcher itself is released under the [MIT License](LICENSE).

## Author

CXPh03n1x (FHSH)

## AI usage announcement

This project was built with the help of Codex and Claude.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) before you open an issue or a pull request, and [SECURITY.md](SECURITY.md) to report a vulnerability. Everyone taking part follows the [Code of Conduct](CODE_OF_CONDUCT.md).
