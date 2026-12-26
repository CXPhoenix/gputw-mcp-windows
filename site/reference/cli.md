# Command line

The package has two programs:

- `gputw-mcp.exe` serves MCP to clients and opens GPUtw MCP Manager.
- `gputw-mcp-cli.exe` is the console tool for keys and the Skill.

Run them from the program folder: `%LOCALAPPDATA%\Programs\GPUtw-MCP` if you used the installer, or the `GPUtw-MCP` folder you extracted from the ZIP. [Linux and macOS](#linux-and-macos) have the same commands with a few differences.

## gputw-mcp.exe {#gputw-mcp-exe}

```text
gputw-mcp.exe --stdio [--key <name>] | --keys | --version | --check-updates
```

| Usage | What it does |
| --- | --- |
| `--stdio` | Serves MCP over stdio. Use this as the command in your MCP client. |
| `--stdio --key <name>` | Same, with the named key `<name>`. The connection refuses to start if that key is missing. |
| no arguments, or `--keys` | Opens GPUtw MCP Manager. |
| `--version` | Prints the version. |
| `--check-updates` | Checks for a newer version of this app and the official GitHub and npm versions, and prints JSON. |

Never pass an API key itself as an argument: both programs refuse it.

## gputw-mcp-cli.exe {#gputw-mcp-cli-exe}

Run `.\gputw-mcp-cli.exe` with no arguments to list every command. Add `--json` for machine-readable output.

```text
gputw-mcp-cli [--json] <command>

  key list [--check]
  key add <name> [--expires <yyyy-mm-dd>|never] [--default] [--stdin] [--no-check]
  key rotate <name> [--expires <yyyy-mm-dd>|never] [--default] [--stdin] [--no-check]
  key rename <old-name> <new-name>
  key remove <name> [--yes]
  key default [<name>|--clear]
  key check [<name>|--all]
  key expires <name> <yyyy-mm-dd>|never
  key command [<name>] [--client codex|claude|agy|json]
  key resolve [--key <name>]
  key import-env [--name <name>] [--remove-env] [--no-check]
  skill install <project-folder> [--agent claude,codex,gemini]
  skill update <project-folder> [--force <file>]… [--force-all] [--downgrade]
  skill update --all [--force-all]
  skill status [<project-folder>]
  skill diff <project-folder> [<file>]
  skill pin <project-folder>
  skill unpin <project-folder>
  skill list
  connections
  web status|start|stop|url|renew|download
  web set [--mode temporary|fixed|local] [--key <name>|--default-key]
          [--hostname <hostname>] [--protocol auto|quic|http2] [--port <port>]
           [--custom-images disabled|create-only|create-and-switch]
  web token [--stdin|--clear]
  --version
```

### Keys {#keys}

| Command | What it does |
| --- | --- |
| `key list [--check]` | Lists named keys: name, default, expiry date, status, key ending and whether a connection uses it. |
| `key add <name>` | Saves a new named key. It asks for the key without echoing it; `--stdin` reads it from standard input. The key is checked against GPUtw unless you add `--no-check`; a rejected key is not saved. |
| `key rotate <name>` | Replaces the key under an existing name. Its expiry date and check history are reset. |
| `key rename <old-name> <new-name>` | Renames a key. Change MCP clients registered with `--key <old-name>`. |
| `key remove <name> [--yes]` | Removes the key from this computer. It stays valid on GPUtw. Without an interactive console, `--yes` is required. |
| `key default [<name>\|--clear]` | Shows, sets or clears the default key. |
| `key check [<name>\|--all]` | Checks keys against GPUtw. |
| `key expires <name> <yyyy-mm-dd>\|never` | Sets or clears a key's expiry date. |
| `key command [<name>] [--client codex\|claude\|agy\|json]` | Prints a registration command for Codex (the default), Claude Code or Antigravity CLI (`agy`), or a JSON configuration. It names the key and never contains it. |
| `key resolve [--key <name>]` | Shows which key `--stdio` would use, and where it comes from. |
| `key import-env` | Imports the `GPUTW_API_KEY` user environment variable as a named key. `--remove-env` deletes the variable afterwards. |

Key names use lowercase letters, digits, underscores and hyphens, start with a letter or digit, and have at most 32 characters.

### Skill {#skill}

| Command | What it does |
| --- | --- |
| `skill install <project-folder>` | Installs the packaged Skill. `--agent` chooses among `claude`, `codex` and `gemini`; all three are the default. |
| `skill update <project-folder>` | Updates one project. Local changes are kept unless you add `--force <file>` or `--force-all`. `--downgrade` takes a *Newer than package* copy back to this package's Skill. |
| `skill update --all` | Updates every project that is not pinned. Only `--force-all` can be combined with `--all`. |
| `skill status [<project-folder>]` | Shows project folder, AI tools, version and status. |
| `skill diff <project-folder> [<file>]` | Shows local changes against the packaged version. |
| `skill pin` / `skill unpin` | Makes `skill update --all` skip a project, or stop skipping it. |
| `skill list` | Lists the projects that have the Skill. |

### Connections {#connections}

`connections` lists the active connections of the current Windows session: process ID, client, key, where the key came from, and when the connection started.

### Web access {#web-access}

| Command | What it does |
| --- | --- |
| `web status` | Shows whether web access is on, and its settings. The secret of the URL is hidden. |
| `web set …` | Changes the settings. `--mode` is `temporary`, `fixed` or `local`; `--protocol` is `auto`, `quic` or `http2`; `--custom-images` is `disabled`, `create-only` or `create-and-switch` ([Custom images](../guide/web-access#custom-images)). They apply from the next start. |
| `web token [--stdin\|--clear]` | Saves the token of your own Cloudflare tunnel, or removes it. The token is never an argument. |
| `web download` | Downloads cloudflared. By doing so you accept Cloudflare's license and terms of service. |
| `web start` / `web stop` | Starts web access and waits until the URL works, or stops it. **In the mode `temporary`, every start has a new URL.** |
| `web url` | Prints the whole URL. Treat it like a password. |
| `web renew` | Replaces the secret of the URL. Earlier URLs stop working at once. |

See [Browser AI](../guide/web-access) for the setup.

## Linux and macOS {#linux-and-macos}

The programs are called `gputw-mcp` and `gputw-mcp-cli`, without `.exe`. `gputw-mcp-cli` is a link to `gputw-mcp`, so `gputw-mcp key …` works too. These things differ:

- There is no GPUtw MCP Manager: `gputw-mcp` needs an argument, and `--keys` is not available.
- `key import-env` is not available.
- `key command` prints a command for a POSIX shell instead of PowerShell.
- `key add`, `key rotate` and `web token` need a terminal or `--stdin`. On Windows, they open a window when there is no console.
- `connections` lists the connections of your account.

See [Linux and macOS](../guide/linux-macos) for the installation and everything else.
