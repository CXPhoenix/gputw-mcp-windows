# 建置與測試

建置 Windows 套件需要 Windows x64、Rust MSVC 工具鏈、Windows SDK、PowerShell 7 及 Windows 的 `tar.exe`。第一次建置需要能下載固定版本的上游套件。

```powershell
.\package-windows.ps1
cargo test --locked --manifest-path tray/Cargo.toml
python -m unittest discover -s tests -v
```

建置會產生 `dist/GPUtw-MCP`（含 `gputw-mcp.exe` 與 `gputw-mcp-cli.exe`）和 `dist/GPUtw-MCP-windows-x64.zip`。

## Linux 與 macOS {#linux-and-macos}

這些套件要在 Linux 或 macOS 上建置，需要 PowerShell 7.4 以上、Rust 與 `tar`。Linux 還需要 `musl-gcc`（Debian 與 Ubuntu 的 `musl-tools` 套件），macOS 還需要 Xcode command line tools。請先新增一次 Rust target，例如 `x86_64-unknown-linux-musl`：

```sh
rustup target add x86_64-unknown-linux-musl
pwsh ./package-unix.ps1
```

除非加上 `-Platform`，否則指令碼會為目前電腦的平台建置，並產生 `dist/GPUtw-MCP-<platform>.tar.gz`。其他 target 是 `aarch64-unknown-linux-musl`、`x86_64-apple-darwin` 與 `aarch64-apple-darwin`。

## 安裝程式 {#installer}

建置安裝程式需要 [Inno Setup 6](https://jrsoftware.org/isinfo.php)，可執行 `winget install --id JRSoftware.InnoSetup -e` 安裝。請先建置套件：`package-installer.ps1` 會把完成的 ZIP 包裝成 `dist/GPUtw-MCP-windows-x64-setup.exe`。

```powershell
.\package-installer.ps1
python -m unittest discover -s tests -p test_installer.py -v
```

安裝程式測試會為獨立測試群組另外建置一個安裝程式，並在你的 Windows 帳號下實際安裝、更新與解除安裝，涵蓋有無 MCP 連線的情況。`test_in_app_update.py` 還會建置測試版的啟動器，並從程式內更新它。

## 桌面整合測試 {#desktop-integration-test}

桌面整合測試需要 Python 3.10 以上，以及檔案總管正在執行的互動式 Windows 工作階段。測試涵蓋 MCP 初始化、圖示註冊、多用戶端關閉、重新連線，以及在獨立測試群組中的具名金鑰。它也會在暫存專案中安裝、修改並更新 Skill。

## 本文件 {#this-documentation}

本站位於 `site/`，以 VitePress 建置。建置時也會為每個頁面及整份文件，以每種語言各產生一份 Markdown 與 PDF 檔案。

```powershell
cd site
npm ci
npx playwright install chromium
npm run build
```

`site/scripts/capture-screenshots.py` 會在獨立測試群組中使用示範資料，擷取英文與繁體中文版應用程式的螢幕截圖。

## 貢獻 {#contributing}

回報問題時，請附上啟動器版本、套件內的 `upstream.json`、作業系統與版本、MCP 用戶端與重現步驟。分享任何日誌前，請移除 API 金鑰和帳號專用資料。若修改 stdio 或通知區域圖示，提交前請執行桌面整合測試。

## 授權與出處聲明 {#license-and-attribution}

發行套件的 `licenses/` 收錄 GPUtw MCP、Node.js 和內含相依套件的授權與聲明。本專案獨立維護的啟動器採用 [MIT 授權](https://github.com/CXPhoenix/gputw-mcp-windows/blob/main/LICENSE)。
