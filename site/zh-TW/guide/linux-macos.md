# Linux 與 macOS

GPUtw MCP 也能在 Linux 與 macOS 上執行，但沒有圖形介面，請在終端機以 `gputw-mcp-cli` 管理。本專案以 Windows 為主，其他頁面都先說明 Windows 版；這一頁說明不同之處。

| 功能 | Windows | Linux 與 macOS |
| --- | --- | --- |
| Codex、Claude Code 等 MCP 用戶端的本機連線 | 有 | 有 |
| [具名金鑰](./api-keys)、預設金鑰、到期日 | 有 | 有 |
| 專案中的 [GPUtw Skill](./skill) | 有 | 有 |
| 供瀏覽器 AI 使用的[瀏覽器存取](./web-access) | 有 | 有 |
| 「GPUtw MCP 管理」與[通知區域圖示](./notification-area) | 有 | 無 |
| 平台狀態與平台公告 | 有 | 無 |
| 安裝程式與程式內更新 | 有 | 無 |
| 金鑰的警告 | 通知 | [MCP 用戶端的記錄檔](#messages) |

## 系統需求 {#requirements}

| 電腦 | `uname -sm` 顯示 | 套件 |
| --- | --- | --- |
| Linux，x64 | `Linux x86_64` | `GPUtw-MCP-linux-x64.tar.gz` |
| Linux，arm64 | `Linux aarch64` | `GPUtw-MCP-linux-arm64.tar.gz` |
| Intel 處理器的 Mac | `Darwin x86_64` | `GPUtw-MCP-macos-x64.tar.gz` |
| Apple 晶片的 Mac | `Darwin arm64` | `GPUtw-MCP-macos-arm64.tar.gz` |

- **Linux** 需要 glibc 2.28 以上，例如 Debian 10、Ubuntu 20.04 或 RHEL 8。執行 `ldd --version` 可查看版本。Alpine Linux 這類不使用 glibc 的發行版無法執行。
- **macOS** 需要 11 以上。要透過 Cloudflare 使用瀏覽器存取時，因為 `cloudflared` 的需求，必須是 13 以上。

這些限制來自 GPUtw MCP 使用的程式。套件已內附 Node.js 22，不需要自行安裝。

## 安裝 {#install}

請在終端機下載，macOS 也一樣：[以瀏覽器下載的檔案在 macOS 上會被阻擋](#gatekeeper)。請將 `platform` 設為 `linux-x64`、`linux-arm64`、`macos-x64` 或 `macos-arm64`：

```sh
platform=linux-x64
mkdir -p ~/.local/opt
cd ~/.local/opt
curl -fLO "https://github.com/CXPhoenix/gputw-mcp-windows/releases/latest/download/GPUtw-MCP-$platform.tar.gz"
```

### 檢查下載的檔案 {#check-the-download}

請比對檔案的 SHA-256 與[發行說明](https://github.com/CXPhoenix/gputw-mcp-windows/releases/latest)中的值，相符再繼續。

Linux：

```sh
sha256sum "GPUtw-MCP-$platform.tar.gz"
```

macOS：

```sh
shasum -a 256 "GPUtw-MCP-$platform.tar.gz"
```

### 解壓縮 {#extract}

```sh
tar -xzf "GPUtw-MCP-$platform.tar.gz"
rm "GPUtw-MCP-$platform.tar.gz"
~/.local/opt/GPUtw-MCP/gputw-mcp --version
```

請保留完整的 `GPUtw-MCP` 資料夾。你也可以放在其他位置，只要是固定位置，而且只有你能寫入。

### 在 ~/.local/bin 建立連結 {#links}

這個步驟可以省略。建立連結後，在任何資料夾都能執行 `gputw-mcp-cli`：

```sh
mkdir -p ~/.local/bin
ln -sf ~/.local/opt/GPUtw-MCP/gputw-mcp ~/.local/opt/GPUtw-MCP/gputw-mcp-cli ~/.local/bin/
```

`~/.local/bin` 必須在 `PATH` 中。macOS 預設通常沒有，請在 `~/.zshrc` 加入 `export PATH="$HOME/.local/bin:$PATH"`，再開啟新的終端機。

本頁的指令都寫成 `gputw-mcp-cli`。沒有建立連結時，請改成 `~/.local/opt/GPUtw-MCP/gputw-mcp-cli`。

### 如果 macOS 阻擋程式 {#gatekeeper}

套件沒有經過 Apple 公證。瀏覽器會為下載的檔案加上標記，而 Gatekeeper 會拒絕開啟有標記但未經公證的程式。`curl` 不會加上這個標記。

如果是用瀏覽器下載的，請刪除檔案與資料夾，依照上面的步驟用 `curl` 重新下載。無法這樣做時，請先檢查 SHA-256，再移除解壓縮後資料夾的標記：

```sh
xattr -dr com.apple.quarantine ~/.local/opt/GPUtw-MCP
```

## 新增金鑰 {#add-a-key}

公開目錄可免金鑰查詢。使用帳號專用工具前，請把在 GPUtw 建立的金鑰存成[具名金鑰](./api-keys)：

```sh
gputw-mcp-cli key add school --default
```

指令會在終端機要求輸入金鑰，且不在畫面上顯示。金鑰一律不能放在參數中。要從密碼管理工具等其他程式讀取時，請用管線傳給 `key add school --stdin`。

`key import-env` 無法使用，因為 Linux 與 macOS 沒有像 Windows 那樣的使用者環境變數。在 shell 中 export 的 `GPUTW_API_KEY` 可能會經由 MCP 用戶端傳給啟動器，並優先於預設金鑰；使用具名金鑰時，請從 shell 的設定檔移除它。`--key` 一律最優先。

## 登錄到 AI 工具 {#register-with-your-ai-tool}

Codex：

```sh
codex mcp add gputw -- "$HOME/.local/opt/GPUtw-MCP/gputw-mcp" --stdio
```

Claude Code：

```sh
claude mcp add --scope user gputw -- "$HOME/.local/opt/GPUtw-MCP/gputw-mcp" --stdio
```

Antigravity CLI（`agy`）：

```sh
agy mcp add gputw -- "$HOME/.local/opt/GPUtw-MCP/gputw-mcp" --stdio
```

這些連線使用預設金鑰。要使用其他金鑰，請在最後加上 `--key <name>`，或讓啟動器印出完整的指令：

```sh
gputw-mcp-cli key command school --client claude
```

`--client` 可用 `codex`、`claude`、`agy` 或 `json`。如果 Claude Code 已有 `gputw` 的登錄，請先執行 `claude mcp remove --scope user gputw`。

重新開啟 AI 工具，請它透過 `list-gpus` 查詢公開 GPU 目錄。

## 安裝 Skill {#install-the-skill}

```sh
gputw-mcp-cli skill install ~/work/my-project
gputw-mcp-cli skill status
gputw-mcp-cli skill update --all
```

安裝了哪些內容，以及更新如何保留你的修改，請參閱 [GPUtw Skill](./skill)。

## 瀏覽器存取 {#web-access}

各種網址的差別，以及如何把網址加入 AI 工具，請參閱[瀏覽器 AI](./web-access)。使用臨時網址：

```sh
gputw-mcp-cli web download
gputw-mcp-cli web set --mode temporary --key school
gputw-mcp-cli web start
gputw-mcp-cli web url
```

`web download` 會下載 Cloudflare 的 `cloudflared`，執行即表示你接受 Cloudflare 的授權與服務條款。每個版本的 GPUtw MCP 只需要下載一次。`web start` 會等到網址可用，`web url` 會顯示網址。關閉終端機後，瀏覽器存取仍會繼續，直到你停止它。**臨時網址每次啟動都會變。**

使用固定網址時，請先依照[固定網址](./web-access#fixed-url)在 Cloudflare 設定 Tunnel，再執行：

```sh
gputw-mcp-cli web token
gputw-mcp-cli web set --mode fixed --hostname mcp.example.com --key school
gputw-mcp-cli web start
```

`web token` 會要求輸入 Tunnel token，且不在畫面上顯示。

| 指令 | 作用 |
| --- | --- |
| `gputw-mcp-cli web status` | 顯示瀏覽器存取是否啟動，以及目前設定。 |
| `gputw-mcp-cli web stop` | 停止瀏覽器存取。 |
| `gputw-mcp-cli web renew` | 網址可能外洩時，更換網址密碼。 |

::: warning 請把網址當成密碼保管
拿到完整網址的人就能使用背後的金鑰。不需要時請停止瀏覽器存取。
:::

## 金鑰與資料的位置 {#where-keys-and-data-are}

| | Linux | macOS |
| --- | --- | --- |
| 具名金鑰、網址密碼、Tunnel token | Secret Service，例如 GNOME Keyring、KWallet 或 KeePassXC | 登入鑰匙圈 |
| 資料夾 | `~/.local/share/gputw-mcp` | `~/Library/Application Support/GPUtw-MCP` |

資料夾裡有金鑰名稱與日期、瀏覽器存取的設定與記錄檔（`web-access.log`）、Skill 專案清單，以及下載的 `cloudflared`。只有你的帳號能開啟它，裡面不含金鑰本身。

### macOS 詢問權限 {#keychain-permission}

macOS 可能會詢問是否允許 `gputw-mcp` 使用鑰匙圈中的金鑰。請確認名稱是 `gputw-mcp`，輸入 macOS 密碼，並選 **「永遠允許」**。若選 **「允許」**，下次還會再問。

更新後程式已經不同，macOS 會為每支金鑰再問一次。等待回答時，AI 工具可能會放棄連線，所以請先在終端機回答：

```sh
gputw-mcp-cli key check --all
gputw-mcp-cli web status
```

只有使用瀏覽器存取時才需要第二行指令。

## 沒有金鑰儲存服務的伺服器與容器 {#without-a-key-store}

伺服器、容器或 WSL 通常沒有 Secret Service。GPUtw MCP 不會自行把金鑰寫進檔案。這時金鑰與瀏覽器存取的指令會失敗，代碼是 `vault-unavailable`（加上 `--json` 會顯示）。

請改在 MCP 用戶端的設定中，為這個伺服器設定 `GPUTW_API_KEY`。大部分用戶端讀取這樣的 JSON：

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

Codex 使用 `~/.codex/config.toml`：

```toml
[mcp_servers.gputw]
command = "/home/me/.local/opt/GPUtw-MCP/gputw-mcp"
args = ["--stdio"]
env = { GPUTW_API_KEY = "gputw_live_…" }
```

請填入你自己資料夾的完整路徑。

::: warning 金鑰在設定檔中是明文
能讀取這個檔案的程式都能讀到金鑰。請使用權限盡量小的金鑰，讓檔案只有你能讀取（`chmod 600`），而且一律不要提交到 git。
:::

| 沒有金鑰儲存服務時 | |
| --- | --- |
| 可以使用 | 以 `GPUTW_API_KEY` 執行 `--stdio`，或不用金鑰查詢公開目錄；Skill；`--check-updates` |
| 無法使用 | 具名金鑰、預設金鑰、`--key <name>`、瀏覽器存取 |

在 Linux 桌面環境出現同樣的代碼，表示沒有執行中的 Secret Service，或它沒有解鎖。請啟動或安裝 GNOME Keyring、KWallet 或 KeePassXC；如果它有 Secret Service 整合的設定，請一併開啟，並將它解鎖。在 Mac 上則表示登入鑰匙圈已鎖定、沒有取得權限，或 macOS 無法詢問你，例如透過 SSH 連線時。

## 訊息 {#messages}

Linux 與 macOS 沒有通知。金鑰無效、已過到期日或即將到期，或啟動器拒絕連線（例如找不到 `--key` 指定的金鑰）時，啟動器會在標準錯誤輸出寫一行訊息。MCP 用戶端通常會把它留在這個伺服器的記錄檔中。預設金鑰無法讀取時，連線會在沒有金鑰的情況下啟動，並寫出一行說明。

如果連線沒有啟動，或帳號專用工具無法使用，請查看該記錄檔，或在終端機檢查：

```sh
gputw-mcp-cli key resolve
gputw-mcp-cli key list --check
```

訊息使用繁體中文或英文，依序參考 `LC_ALL`、`LC_MESSAGES` 與 `LANG`；三者都沒有指定語言時，macOS 會使用系統的偏好語言。

## 更新 {#update}

在 Linux 與 macOS 上，GPUtw MCP 不會自行更新。要查看是否有新版本，請執行：

```sh
~/.local/opt/GPUtw-MCP/gputw-mcp --check-updates
```

輸出中的 `app` 是本程式。更新步驟：

1. 關閉 AI 工具，並執行 `gputw-mcp-cli web stop`。
2. 依照[安裝](#install)的說明下載並檢查新的套件，先不要解壓縮。
3. 在設定 `platform` 的那個終端機中，替換整個資料夾。請勿直接解壓縮覆蓋舊資料夾。

   ```sh
   cd ~/.local/opt
   rm -rf GPUtw-MCP
   tar -xzf "GPUtw-MCP-$platform.tar.gz"
   rm "GPUtw-MCP-$platform.tar.gz"
   ```

4. 在 macOS 上，[回答金鑰的權限詢問](#keychain-permission)。
5. 如果使用 Tunnel，請執行 `gputw-mcp-cli web download`：新版本可能需要另一個版本的 `cloudflared`。
6. 重新開啟 AI 工具，並以 `gputw-mcp-cli skill update --all` 更新專案中的 Skill。

路徑沒有改變，所以 AI 工具不必重新登錄。金鑰與設定不在這個資料夾裡，都會保留。

## 移除 {#remove}

1. 停止瀏覽器存取，移除 Tunnel token 與金鑰。請對 `key list` 列出的每個名稱各執行一次 `key remove`。

   ```sh
   gputw-mcp-cli web stop
   gputw-mcp-cli web token --clear
   gputw-mcp-cli key list
   gputw-mcp-cli key remove school
   ```

2. 執行 `codex mcp remove gputw`、`claude mcp remove --scope user gputw` 或 `agy mcp remove gputw`，移除 AI 工具中的登錄。
3. 刪除程式、連結與資料夾。

   Linux：

   ```sh
   rm -rf ~/.local/opt/GPUtw-MCP ~/.local/share/gputw-mcp
   rm -f ~/.local/bin/gputw-mcp ~/.local/bin/gputw-mcp-cli
   ```

   macOS：

   ```sh
   rm -rf ~/.local/opt/GPUtw-MCP ~/Library/Application\ Support/GPUtw-MCP
   rm -f ~/.local/bin/gputw-mcp ~/.local/bin/gputw-mcp-cli
   ```

專案中的 Skill 副本會保留。如果用過瀏覽器存取，網址密碼也會留在金鑰儲存服務；沒有本程式時，它不能開啟任何東西。移除的金鑰在 GPUtw 上仍然有效，要停用請到 GPUtw 撤銷。
