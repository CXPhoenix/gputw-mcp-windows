# Linux and macOS

GPUtw MCP also runs on Linux and macOS, without a graphical interface. You manage it with `gputw-mcp-cli` in a terminal. The project started on Windows, and the other pages describe the Windows version first; this page describes what is different.

| Function | Windows | Linux and macOS |
| --- | --- | --- |
| Local connections for Codex, Claude Code and other MCP clients | Yes | Yes |
| [Named keys](./api-keys), the default key, expiry dates | Yes | Yes |
| [GPUtw Skill](./skill) in your projects | Yes | Yes |
| [Web access](./web-access) for browser AI | Yes | Yes |
| GPUtw MCP Manager and the [notification-area icon](./notification-area) | Yes | No |
| Platform status and announcements | Yes | No |
| Installer and updates inside the app | Yes | No |
| Warnings about keys | Notifications | [Log of the MCP client](#messages) |

## Requirements {#requirements}

| Computer | `uname -sm` prints | Package |
| --- | --- | --- |
| Linux, x64 | `Linux x86_64` | `GPUtw-MCP-linux-x64.tar.gz` |
| Linux, arm64 | `Linux aarch64` | `GPUtw-MCP-linux-arm64.tar.gz` |
| Mac with an Intel processor | `Darwin x86_64` | `GPUtw-MCP-macos-x64.tar.gz` |
| Mac with Apple silicon | `Darwin arm64` | `GPUtw-MCP-macos-arm64.tar.gz` |

- **Linux** needs glibc 2.28 or later, for example Debian 10, Ubuntu 20.04 or RHEL 8. `ldd --version` shows yours. Distributions without glibc, such as Alpine Linux, do not work.
- **macOS** needs version 11 or later. For web access through Cloudflare it needs version 13 or later, because of `cloudflared`.

Both limits come from the programs GPUtw MCP uses. Node.js 22 is in the package, so you do not install it yourself.

## Install {#install}

Download in the terminal, on macOS too: a [download from a browser is blocked there](#gatekeeper). Set `platform` to `linux-x64`, `linux-arm64`, `macos-x64` or `macos-arm64`:

```sh
platform=linux-x64
mkdir -p ~/.local/opt
cd ~/.local/opt
curl -fLO "https://github.com/CXPhoenix/gputw-mcp-windows/releases/latest/download/GPUtw-MCP-$platform.tar.gz"
```

### Check the download {#check-the-download}

Compare the SHA-256 of the file with the one in the [release notes](https://github.com/CXPhoenix/gputw-mcp-windows/releases/latest). Continue only if they match.

On Linux:

```sh
sha256sum "GPUtw-MCP-$platform.tar.gz"
```

On macOS:

```sh
shasum -a 256 "GPUtw-MCP-$platform.tar.gz"
```

### Extract it {#extract}

```sh
tar -xzf "GPUtw-MCP-$platform.tar.gz"
rm "GPUtw-MCP-$platform.tar.gz"
~/.local/opt/GPUtw-MCP/gputw-mcp --version
```

Keep the entire `GPUtw-MCP` folder together. You can use another location, as long as it is permanent and only you can write to it.

### Links in ~/.local/bin {#links}

This step is optional. With these links you can run `gputw-mcp-cli` from any folder:

```sh
mkdir -p ~/.local/bin
ln -sf ~/.local/opt/GPUtw-MCP/gputw-mcp ~/.local/opt/GPUtw-MCP/gputw-mcp-cli ~/.local/bin/
```

`~/.local/bin` must be in your `PATH`. On macOS it usually is not: add `export PATH="$HOME/.local/bin:$PATH"` to `~/.zshrc` and open a new terminal.

The commands on this page use `gputw-mcp-cli`. Without the links, write `~/.local/opt/GPUtw-MCP/gputw-mcp-cli` instead.

### If macOS blocks the program {#gatekeeper}

The package is not notarized by Apple. A browser marks what it downloads, and Gatekeeper refuses to open a marked program that is not notarized. `curl` sets no such mark.

If you used a browser, delete the file and the folder, and download again with `curl` as above. If you cannot do that, check the SHA-256 first, then remove the mark from the extracted folder:

```sh
xattr -dr com.apple.quarantine ~/.local/opt/GPUtw-MCP
```

## Add a key {#add-a-key}

Public catalog queries work without a key. For account tools, save a key you created on GPUtw as a [named key](./api-keys):

```sh
gputw-mcp-cli key add school --default
```

The command asks for the key in the terminal and does not show it. A key is never an argument. To read it from another program, such as a password manager, pipe it to `key add school --stdin`.

`key import-env` is not available, because Linux and macOS have no user variable like the one in Windows. A `GPUTW_API_KEY` that you export in your shell can reach the launcher through the MCP client. It then comes before the default key, so remove it from your shell configuration if you use named keys. `--key` always comes first.

## Register with your AI tool {#register-with-your-ai-tool}

Codex:

```sh
codex mcp add gputw -- "$HOME/.local/opt/GPUtw-MCP/gputw-mcp" --stdio
```

Claude Code:

```sh
claude mcp add --scope user gputw -- "$HOME/.local/opt/GPUtw-MCP/gputw-mcp" --stdio
```

Antigravity CLI (`agy`):

```sh
agy mcp add gputw -- "$HOME/.local/opt/GPUtw-MCP/gputw-mcp" --stdio
```

These connections use the default key. To use another one, add `--key <name>` at the end, or let the launcher print the whole command:

```sh
gputw-mcp-cli key command school --client claude
```

`--client` takes `codex`, `claude`, `agy` or `json`. If Claude Code already has a `gputw` registration, run `claude mcp remove --scope user gputw` first.

Restart the AI tool and ask it to query the public GPU catalog with `list-gpus`.

## Install the Skill {#install-the-skill}

```sh
gputw-mcp-cli skill install ~/work/my-project
gputw-mcp-cli skill status
gputw-mcp-cli skill update --all
```

See [GPUtw Skill](./skill) for what is installed and how updates keep your changes.

## Web access {#web-access}

[Browser AI](./web-access) explains the kinds of URL and how to add one to an AI tool. For a temporary URL:

```sh
gputw-mcp-cli web download
gputw-mcp-cli web set --mode temporary --key school
gputw-mcp-cli web start
gputw-mcp-cli web url
```

`web download` gets Cloudflare's `cloudflared`; with it you accept Cloudflare's license and terms of service. You need it only once for each version of GPUtw MCP. `web start` waits until the URL works, and `web url` prints it. Web access goes on after you close the terminal, until you stop it. **Every start creates a new temporary URL.**

For a fixed URL, set up the tunnel in Cloudflare as described in [Fixed URL](./web-access#fixed-url), then:

```sh
gputw-mcp-cli web token
gputw-mcp-cli web set --mode fixed --hostname mcp.example.com --key school
gputw-mcp-cli web start
```

`web token` asks for the tunnel token without showing it.

| Command | What it does |
| --- | --- |
| `gputw-mcp-cli web status` | Shows whether web access is on, and its settings. |
| `gputw-mcp-cli web stop` | Stops it. |
| `gputw-mcp-cli web renew` | Replaces the secret of the URL, if someone else may have it. |

::: warning Treat the URL like a password
Anyone who has the whole URL can use the key behind it. Stop web access when you do not need it.
:::

## Where keys and data are {#where-keys-and-data-are}

| | Linux | macOS |
| --- | --- | --- |
| Named keys, the URL secret, the tunnel token | Secret Service, for example GNOME Keyring, KWallet or KeePassXC | Login keychain |
| Data folder | `~/.local/share/gputw-mcp` | `~/Library/Application Support/GPUtw-MCP` |

The data folder holds key names and dates, the web access settings and log (`web-access.log`), the list of Skill projects and the downloaded `cloudflared`. Only your account can open it, and it contains no key.

### macOS asks for permission {#keychain-permission}

macOS can ask whether `gputw-mcp` may use a key in your keychain. Check that the name is `gputw-mcp`, enter your macOS password and choose **Always Allow**. With **Allow**, it asks again the next time.

After an update, macOS asks once more for each key, because the program has changed. An AI tool may give up on the connection while the question waits, so answer the questions in a terminal first:

```sh
gputw-mcp-cli key check --all
gputw-mcp-cli web status
```

The second command is only needed if you use web access.

## Servers and containers without a key store {#without-a-key-store}

A server, a container or WSL usually has no Secret Service. GPUtw MCP does not write keys to a file by itself. Commands for keys and web access then fail with the code `vault-unavailable`, which `--json` shows.

Set `GPUTW_API_KEY` for this server in the configuration of your MCP client instead. Most clients read JSON like this:

```json
{
  "mcpServers": {
    "gputw": {
      "command": "/home/me/.local/opt/GPUtw-MCP/gputw-mcp",
      "args": ["--stdio"],
      "env": { "GPUTW_API_KEY": "gputw_live_…" }
    }
  }
}
```

Codex uses `~/.codex/config.toml`:

```toml
[mcp_servers.gputw]
command = "/home/me/.local/opt/GPUtw-MCP/gputw-mcp"
args = ["--stdio"]
env = { GPUTW_API_KEY = "gputw_live_…" }
```

Use the full path of your own folder.

::: warning The key is plain text there
Every program that can read the file can read the key. Use a key with as few permissions as possible, make the file readable only by you (`chmod 600`), and never commit it.
:::

| Without a key store | |
| --- | --- |
| Works | `--stdio` with `GPUTW_API_KEY`, or without a key for the public catalog; the Skill; `--check-updates` |
| Does not work | Named keys, the default key, `--key <name>`, web access |

On a Linux desktop the same code means that no Secret Service is running, or that it stayed locked. Start or install GNOME Keyring, KWallet or KeePassXC, turn on its Secret Service integration if it has such a setting, and unlock it. On a Mac it means that the login keychain is locked, that permission was denied, or that macOS cannot ask you, for example over SSH.

## Messages {#messages}

There are no notifications. The launcher writes a line to standard error when a key is rejected, expired or about to expire, or when it refuses a connection, for example because the key named by `--key` is missing. MCP clients usually keep these lines in their log for the server. If the default key cannot be read, the connection starts without a key, and a line says so.

If a connection does not start or account tools do not work, look in that log, or check in a terminal:

```sh
gputw-mcp-cli key resolve
gputw-mcp-cli key list --check
```

Messages are in Traditional Chinese or English. The language follows `LC_ALL`, `LC_MESSAGES` and `LANG`, and on macOS the preferred language when none of them names one.

## Update {#update}

GPUtw MCP does not update itself on Linux and macOS. To see whether there is a newer version, run:

```sh
~/.local/opt/GPUtw-MCP/gputw-mcp --check-updates
```

In the output, `app` is this app. To update:

1. Close your AI tools and run `gputw-mcp-cli web stop`.
2. Download and check the new package as described under [Install](#install), but do not extract it yet.
3. Replace the whole folder, in the terminal where you set `platform`. Do not extract over the old folder.

   ```sh
   cd ~/.local/opt
   rm -rf GPUtw-MCP
   tar -xzf "GPUtw-MCP-$platform.tar.gz"
   rm "GPUtw-MCP-$platform.tar.gz"
   ```

4. On macOS, [answer the questions about your keys](#keychain-permission).
5. If you use a tunnel, run `gputw-mcp-cli web download`: the new version may need another `cloudflared`.
6. Open your AI tools again, and update the Skill in your projects with `gputw-mcp-cli skill update --all`.

The path stays the same, so your AI tools stay registered. Your keys and settings are not in this folder and are kept.

## Remove {#remove}

1. Stop web access, and remove the tunnel token and your keys. Repeat `key remove` for each name that `key list` shows.

   ```sh
   gputw-mcp-cli web stop
   gputw-mcp-cli web token --clear
   gputw-mcp-cli key list
   gputw-mcp-cli key remove school
   ```

2. Remove the registration from your AI tools with `codex mcp remove gputw`, `claude mcp remove --scope user gputw` or `agy mcp remove gputw`.
3. Delete the program, the links and the data folder.

   On Linux:

   ```sh
   rm -rf ~/.local/opt/GPUtw-MCP ~/.local/share/gputw-mcp
   rm -f ~/.local/bin/gputw-mcp ~/.local/bin/gputw-mcp-cli
   ```

   On macOS:

   ```sh
   rm -rf ~/.local/opt/GPUtw-MCP ~/Library/Application\ Support/GPUtw-MCP
   rm -f ~/.local/bin/gputw-mcp ~/.local/bin/gputw-mcp-cli
   ```

The Skill copies in your projects stay. If you used web access, the secret of its URL also stays in the key store; without the program it opens nothing. Removed keys stay valid on GPUtw until you revoke them there.
