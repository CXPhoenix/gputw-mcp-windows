# Linux and macOS get the core and the command line, without a GUI

The launcher also runs on Linux and macOS: `--stdio` connections, named keys, the Skill and web access, all managed with `gputw-mcp-cli`. The notification-area icon, GPUtw MCP Manager, the installer and in-app updates stay Windows-only, because [ADR 0002](0002-native-win32-key-manager.md) chose plain Win32 for them. What Windows shows as a notification goes to standard error, where MCP clients keep it in their logs.

It is one crate. Modules that are only Win32 windows (`gui`, `tray`, `update`) are left out of the other builds, and the few system services the core needs have one implementation for Windows and one for Unix behind the same functions.

**One program instead of two.** Windows needs a GUI and a console executable. Elsewhere `gputw-mcp-cli` is a symbolic link to `gputw-mcp`. The macOS Keychain also asks for permission per program, so a key added with one program could otherwise not be read by the other without a prompt.

**Keys are in the Keychain or the Secret Service, or nowhere.** macOS keeps them in the login keychain, Linux in whatever provides the Secret Service (GNOME Keyring, KWallet, KeePassXC). A server or container usually has none. The launcher does not fall back to a file by itself, for the reason given in [ADR 0001](0001-keys-in-credential-manager.md): the MCP client sets `GPUTW_API_KEY` there. Named keys and web access need a key store.

**Locked files instead of named kernel objects.** Connections, the web access status and its single instance are small files in the data folder. Whoever owns one holds a lock on it, which the system releases when the process ends, however it ends. Readers trust a file only while it is locked, so nothing has to be cleaned up after a crash and a reused process ID cannot be mistaken for a connection.

**The data folder does not follow `XDG_DATA_HOME`.** MCP clients often start servers with a few variables only (`HOME`, `PATH`, `USER` and the like). A folder that depends on other variables would differ between the terminal and the MCP client, and the client would not find the default key. For the same reason the launcher finds the session bus of the user by itself when `DBUS_SESSION_BUS_ADDRESS` is missing.

**HTTPS with rustls and the system's certificates.** WinHTTP stays on Windows. Elsewhere the launcher uses `ureq` with `rustls`, which needs no OpenSSL. The Linux launcher is linked statically (musl), so only the packaged Node.js decides which distributions work.

## Considered Options

- **A cross-platform GUI toolkit**: the reasons in ADR 0002 still hold, and people on servers and in terminals would not see it.
- **A tray icon only**: Linux desktops differ too much in their support for one, and without the manager its menu would have little to open.
- **A plain-text key file with mode 0600**: works everywhere, but any program or backup of the user reads every key. It can be added as an explicit choice if people ask for it.
- **OpenSSL or `curl` for HTTPS**: another version to match on every distribution, or a program that may be missing.
- **`PR_SET_PDEATHSIG` alone to end child processes**: only Linux has it. On macOS a small guard process ends cloudflared when the launcher is killed.

## Consequences

A macOS package that is not notarized is blocked by Gatekeeper when it was downloaded with a browser. The documentation describes how to download it from a terminal. After an update, macOS asks once per key whether the new program may read it.

There is no in-app update on Linux and macOS. `gputw-mcp --check-updates` still reports new versions.

A downloaded cloudflared cannot be locked against changes by other programs of the same user, as it is on Windows. It is checked before every start, in a folder that only the user can write to.
