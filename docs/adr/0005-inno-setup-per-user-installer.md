# A per-user Inno Setup installer next to the ZIP

Releases carry an installer, `GPUtw-MCP-windows-x64-setup.exe`, next to the portable ZIP. `package-installer.ps1` builds it with Inno Setup 6 from the finished ZIP, so both hold the same files. It installs to `%LOCALAPPDATA%\Programs\GPUtw-MCP` without administrator rights: MCP clients register an absolute path, so updates need a fixed folder, and the launcher's security depends on a folder that only the user can write to. Keys and MCP registrations are per user as well. The wizard does not ask for a folder, because other accounts can often write to one outside the user's profile; `/DIR` or the ZIP still allow another place.

The installer does not register the launcher with AI tools. Its last page offers to open GPUtw MCP Manager, which already walks through adding a key and connecting a tool. Uninstalling keeps saved keys and Skill copies, and leaves the registration in AI tools for the user to remove.

An update or removal while clients are connected stops them through the same named event as **Stop GPUtw MCP** in the tray menu, and closes the manager window. The event stays signalled until the files are replaced, so a client that reconnects is refused instead of locking them. If the files are still in use after that, nothing is changed. The names of that event and the manager's window class are therefore shared between `tray/src/` and `installer/gputw-mcp.iss`; `tests/test_installer.py` checks the event against live connections.

## Considered Options

- **MSI (WiX)**: better for Group Policy and Intune rollouts, but per-user MSIs and four languages take much more work, and nobody has asked for managed deployment.
- **A PowerShell install script**: no build tool, but no interface and no entry in Windows' installed apps.
- **Our own installer in Rust**: no new tool, but updates, removal and locked files would all be ours to write and maintain.
- **Windows Restart Manager for files in use**: Inno Setup supports it for installing but not for uninstalling, and it does not know the launcher's own way to stop.
- **Registering with Codex and Claude Code from the installer**: fewer steps, but it edits other programs' settings and has to handle an existing `gputw` entry.

## Consequences

Building the installer needs Inno Setup 6 on the build machine. The ZIP does not.

The installer is not code-signed, so Windows SmartScreen may warn about it. Release notes should list its SHA-256.
