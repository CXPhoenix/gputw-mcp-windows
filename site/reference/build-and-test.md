# Build and test

For the Windows package, use Windows x64, the Rust MSVC toolchain, the Windows SDK, PowerShell 7, and Windows `tar.exe`. The first build needs access to the pinned upstream downloads.

```powershell
.\package-windows.ps1
cargo test --locked --manifest-path tray/Cargo.toml
python -m unittest discover -s tests -v
```

The build produces `dist/GPUtw-MCP`, which contains `gputw-mcp.exe` and `gputw-mcp-cli.exe`, and `dist/GPUtw-MCP-windows-x64.zip`.

## Linux and macOS {#linux-and-macos}

Build these packages on Linux or macOS with PowerShell 7.4 or later, Rust and `tar`. Linux also needs `musl-gcc`, from the package `musl-tools` on Debian and Ubuntu; macOS needs the Xcode command line tools. Add the Rust target once, for example `x86_64-unknown-linux-musl`:

```sh
rustup target add x86_64-unknown-linux-musl
pwsh ./package-unix.ps1
```

The script builds for the platform of the computer unless you add `-Platform`, and writes `dist/GPUtw-MCP-<platform>.tar.gz`. The other targets are `aarch64-unknown-linux-musl`, `x86_64-apple-darwin` and `aarch64-apple-darwin`.

## Installer {#installer}

The installer needs [Inno Setup 6](https://jrsoftware.org/isinfo.php), which `winget install --id JRSoftware.InnoSetup -e` installs. Build the package first: `package-installer.ps1` wraps the finished ZIP and writes `dist/GPUtw-MCP-windows-x64-setup.exe`.

```powershell
.\package-installer.ps1
python -m unittest discover -s tests -p test_installer.py -v
```

The installer test builds a separate installer for an isolated test group. It installs, updates and removes it under your Windows account, with and without live MCP connections. `test_in_app_update.py` also builds a test version of the launcher and updates it from inside the app.

## Desktop integration test {#desktop-integration-test}

The desktop integration test needs Python 3.10+ and an interactive Windows session with Explorer running. It checks MCP initialization, tray registration, multi-client shutdown, reconnection, and named keys in an isolated test group. It also installs, changes and updates the Skill in a temporary project.

## This documentation {#this-documentation}

The site lives in `site/` and is built with VitePress. Building it also writes a Markdown and a PDF file for every page and for the whole documentation, in every language.

```powershell
cd site
npm ci
npx playwright install chromium
npm run build
```

`site/scripts/capture-screenshots.py` takes the screenshots of the app in English and Traditional Chinese, using demo data in an isolated test group.

## Contributing {#contributing}

Include the launcher version, the packaged `upstream.json`, operating system and version, MCP client, and reproduction steps in bug reports. Remove API keys and account-specific data from any logs you share. For changes to stdio or the notification icon, run the desktop integration test before submitting.

## License and attribution {#license-and-attribution}

The distribution includes the licenses and notices for GPUtw MCP, Node.js, and bundled dependencies in `licenses/`. The launcher itself is released under the [MIT License](https://github.com/CXPhoenix/gputw-mcp-windows/blob/main/LICENSE).
