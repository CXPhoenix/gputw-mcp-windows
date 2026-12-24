# Contributing

Thanks for helping with GPUtw MCP for Windows, Linux and macOS. This is an unofficial, independently maintained launcher: it is not made, endorsed or supported by GPUtw. Problems with the GPUtw platform, its API or the MCP server itself belong with GPUtw, not here.

Everyone taking part follows the [Code of Conduct](CODE_OF_CONDUCT.md). To report a vulnerability, follow [SECURITY.md](SECURITY.md) instead of opening an issue.

## Reporting a bug

Open a [bug report](https://github.com/CXPhoenix/gputw-mcp-windows/issues/new?template=bug_report.yml) and include:

- the launcher version and the packaged `upstream.json`
- your operating system with its version, and your MCP client (for example Codex or Claude Code)
- the steps that reproduce the problem, what you expected and what happened

Remove API keys and account-specific data from any logs or screenshots you share.

## Suggesting a change

Open a [feature request](https://github.com/CXPhoenix/gputw-mcp-windows/issues/new?template=feature_request.yml) before you start on a larger change, so we can agree on the approach first. Small fixes can go straight to a pull request.

## Development setup

### Windows

You need Windows x64, the Rust MSVC toolchain, the Windows SDK, PowerShell 7 and Windows `tar.exe`. The first build downloads the pinned upstream assets.

```powershell
.\package-windows.ps1
cargo test --locked --manifest-path tray/Cargo.toml
python -m unittest discover -s tests -v
```

To build the installer as well, install [Inno Setup 6](https://jrsoftware.org/isinfo.php) and run `.\package-installer.ps1` after `package-windows.ps1`. Without Inno Setup, the installer tests are skipped.

Before you push, run the same checks as CI:

```powershell
cargo fmt --manifest-path tray/Cargo.toml --all -- --check
cargo clippy --locked --manifest-path tray/Cargo.toml --all-targets -- -D warnings
```

For changes to stdio or the notification icon, also run the [desktop integration test](https://cxphoenix.github.io/gputw-mcp-windows/reference/build-and-test#desktop-integration-test) in an interactive Windows session.

### Linux and macOS

You need [Rust](https://rustup.rs) with the target of your computer, a C compiler, `tar`, Python 3.10+ and [PowerShell](https://learn.microsoft.com/powershell/scripting/install/installing-powershell) 7.4 or later. On Linux, the package needs `musl-gcc` as well, which is in `musl-tools` on Debian and Ubuntu. On macOS, `xcode-select --install` installs the C compiler.

| Computer | Rust target |
| --- | --- |
| Linux, x64 | `x86_64-unknown-linux-musl` |
| Linux, arm64 | `aarch64-unknown-linux-musl` |
| Mac with an Intel processor | `x86_64-apple-darwin` |
| Mac with Apple silicon | `aarch64-apple-darwin` |

```sh
rustup target add x86_64-unknown-linux-musl
pwsh ./package-unix.ps1
cargo test --locked --manifest-path tray/Cargo.toml
python3 -m unittest discover -s tests -p test_unix.py -v
```

The formatting and Clippy commands above are the same here. `test_unix.py` skips web access when there is no key store. On a Linux computer without a desktop, this runs it with a temporary one; it needs `dbus` and `gnome-keyring`:

```sh
bash .github/scripts/with-key-store.sh python3 -m unittest discover -s tests -p test_unix.py -v
```

### Documentation

The documentation site lives in `site/` and is written in four languages: English, Traditional Chinese, Japanese and Korean. A page added or changed in one language needs the same change in the other three; the build fails when the locales have different pages.

```powershell
cd site
npm ci
npx playwright install chromium
npm run dev
```

## Pull requests

- Branch from `main` and keep each pull request to one change.
- Fill in the pull request template, including how you verified the change.
- Update the documentation and the READMEs when behaviour changes.
- If the change touches the bundled GPUtw release, check the pins in `upstream.json` and the license notices.

Design decisions are recorded in [`docs/adr/`](docs/adr) and the project's terms in [GLOSSARY.md](GLOSSARY.md). Release notes are written on GitHub Releases; there is no `CHANGELOG.md` (see [ADR 0004](docs/adr/0004-changelog-from-github-releases.md)).

## License

By contributing, you agree that your contributions are licensed under the [MIT License](LICENSE).
