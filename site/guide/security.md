# Security notes

- Keep the `GPUtw-MCP` folder somewhere only you can write to. Anyone who can change the folder can replace the launcher or the bundled Node.js. The installer's default folder is inside your own Windows profile.
- The launcher removes `NODE_OPTIONS`, `NODE_PATH`, `NODE_COMPILE_CACHE`, and `NODE_TLS_REJECT_UNAUTHORIZED` before it starts the official MCP. On networks with a custom certificate authority, use `NODE_EXTRA_CA_CERTS`.
- On Windows, `gputw-mcp.exe` and `gputw-mcp-cli.exe` load run-time DLLs from System32 only. On every system, the launcher and its command line refuse command-line arguments that contain an API key, and they show only the last four characters of a key.
- Skill installation writes only to `.claude\skills\gputw\`, `.claude\commands\gputw-*.md` and `.agents\skills\gputw\` inside the chosen project. It refuses symbolic links and junctions, and checks every packaged Skill file against the SHA-256 pinned in `upstream.json`.
- [Web access](./web-access) listens on 127.0.0.1 only and answers nothing without the secret in the URL. It offers neither `upload-to-vault` nor `exec-in-instance`, refuses [custom images](./web-access#custom-images) unless you allow them, uses named keys only, and keeps its secret and the tunnel token in Windows Credential Manager, or the key store of Linux or macOS. cloudflared is checked against the SHA-256 pinned in `cloudflared.json` before every start. Windows also locks the file against changes while it runs; Linux and macOS cannot, so there it is kept in a folder that only you can write to.

## Where keys are kept {#where-keys-are-kept}

Named keys are stored in Windows Credential Manager for your Windows account, not in files. On macOS they are in the login keychain, and on Linux in the Secret Service. Without one of these, the launcher does not write keys to a file by itself: see [Servers and containers](./linux-macos#without-a-key-store). Registration commands name a key and never contain it.

On Windows, the `GPUTW_API_KEY` user environment variable stores a key as plain text in the registry and passes it to every program you start. Import it as a named key instead (see [API keys](./api-keys#the-gputw-api-key-user-variable)).

## Reporting a problem {#reporting-a-problem}

Remove API keys and account-specific data from any logs you share. See [Build and test](../reference/build-and-test#contributing) for what to include in a bug report.
