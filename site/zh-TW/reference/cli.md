# 命令列

套件包含兩個程式：

- `gputw-mcp.exe` 為用戶端提供 MCP 服務，也會開啟「GPUtw MCP 管理」。
- `gputw-mcp-cli.exe` 是管理金鑰與 Skill 的主控台工具。

請在程式資料夾中執行：使用安裝程式時是 `%LOCALAPPDATA%\Programs\GPUtw-MCP`，使用 ZIP 時是解壓縮後的 `GPUtw-MCP` 資料夾。[Linux 與 macOS](#linux-and-macos) 的指令相同，只有少數差異。

## gputw-mcp.exe {#gputw-mcp-exe}

```text
gputw-mcp.exe --stdio [--key <name>] | --keys | --version | --check-updates
```

| 用法 | 作用 |
| --- | --- |
| `--stdio` | 透過 stdio 提供 MCP 服務。請在 MCP 用戶端中把它設為命令。 |
| `--stdio --key <name>` | 同上，並使用具名金鑰 `<name>`。找不到該金鑰時，連線會拒絕啟動。 |
| 不帶參數，或 `--keys` | 開啟「GPUtw MCP 管理」。 |
| `--version` | 印出版本。 |
| `--check-updates` | 檢查本程式是否有新版本，以及 GitHub 和 npm 上的官方版本，並以 JSON 印出。 |

一律不要把金鑰本身當成參數傳入：兩個程式都會拒絕。

## gputw-mcp-cli.exe {#gputw-mcp-cli-exe}

不帶參數執行 `.\gputw-mcp-cli.exe` 會列出所有指令。加上 `--json` 會輸出供程式讀取的格式。

```text
用法：gputw-mcp-cli [--json] <指令>

  key list [--check]
  key add <名稱> [--expires <yyyy-mm-dd>|never] [--default] [--stdin] [--no-check]
  key rotate <名稱> [--expires <yyyy-mm-dd>|never] [--default] [--stdin] [--no-check]
  key rename <舊名稱> <新名稱>
  key remove <名稱> [--yes]
  key default [<名稱>|--clear]
  key check [<名稱>|--all]
  key expires <名稱> <yyyy-mm-dd>|never
  key command [<名稱>] [--client codex|claude|agy|json]
  key resolve [--key <名稱>]
  key import-env [--name <名稱>] [--remove-env] [--no-check]
  skill install <專案資料夾> [--agent claude,codex,gemini]
  skill update <專案資料夾> [--force <檔案>]… [--force-all] [--downgrade]
  skill update --all [--force-all]
  skill status [<專案資料夾>]
  skill diff <專案資料夾> [<檔案>]
  skill pin <專案資料夾>
  skill unpin <專案資料夾>
  skill list
  connections
  web status|start|stop|url|renew|download
  web set [--mode temporary|fixed|local] [--key <name>|--default-key]
          [--hostname <hostname>] [--protocol auto|quic|http2] [--port <port>]
           [--custom-images disabled|create-only|create-and-switch]
  web token [--stdin|--clear]
  --version
```

### 金鑰 {#keys}

| 指令 | 作用 |
| --- | --- |
| `key list [--check]` | 列出具名金鑰：名稱、預設、到期日、狀態、金鑰結尾，以及是否有連線使用中。 |
| `key add <name>` | 儲存一支新的具名金鑰。會要求輸入金鑰，且不在畫面上顯示；`--stdin` 改從標準輸入讀取。除非加上 `--no-check`，否則會向 GPUtw 檢查金鑰；金鑰無效時不會儲存。 |
| `key rotate <name>` | 以新金鑰取代既有名稱下的金鑰。它的到期日與檢查紀錄會重設。 |
| `key rename <old-name> <new-name>` | 重新命名金鑰。請修改以 `--key <old-name>` 登錄的 MCP 用戶端。 |
| `key remove <name> [--yes]` | 從這台電腦移除金鑰。它在 GPUtw 上仍然有效。沒有互動式主控台時，必須加上 `--yes`。 |
| `key default [<name>\|--clear]` | 顯示、設定或清除預設金鑰。 |
| `key check [<name>\|--all]` | 向 GPUtw 檢查金鑰。 |
| `key expires <name> <yyyy-mm-dd>\|never` | 設定或清除金鑰的到期日。 |
| `key command [<name>] [--client codex\|claude\|agy\|json]` | 印出 Codex（預設）、Claude Code 或 Antigravity CLI（`agy`）的登錄指令，或 JSON 設定。指令只寫金鑰名稱，一律不含金鑰本身。 |
| `key resolve [--key <name>]` | 顯示 `--stdio` 會使用哪一支金鑰，以及它的來源。 |
| `key import-env` | 把使用者環境變數 `GPUTW_API_KEY` 匯入為具名金鑰。`--remove-env` 會在匯入後刪除這個變數。 |

金鑰名稱只能用小寫英文字母、數字、底線和連字號，以字母或數字開頭，最多 32 個字元。

### Skill {#skill}

| 指令 | 作用 |
| --- | --- |
| `skill install <project-folder>` | 安裝套件內的 Skill。`--agent` 從 `claude`、`codex` 與 `gemini` 中選擇；預設三者全選。 |
| `skill update <project-folder>` | 更新一個專案。除非加上 `--force <file>` 或 `--force-all`，否則保留本地修改。`--downgrade` 會把 *比套件新* 的副本換回這個套件的 Skill。 |
| `skill update --all` | 更新所有未釘選的專案。`--all` 只能搭配 `--force-all`。 |
| `skill status [<project-folder>]` | 顯示專案資料夾、AI 工具、版本與狀態。 |
| `skill diff <project-folder> [<file>]` | 列出本地修改與套件內版本的差異。 |
| `skill pin` / `skill unpin` | 讓 `skill update --all` 略過某個專案，或不再略過。 |
| `skill list` | 列出已安裝 Skill 的專案。 |

### 連線 {#connections}

`connections` 列出目前 Windows 工作階段中使用中的連線：行程 ID、用戶端、金鑰、金鑰來源，以及連線開始的時間。

### 瀏覽器存取 {#web-access}

| 指令 | 作用 |
| --- | --- |
| `web status` | 顯示瀏覽器存取是否啟動，以及目前設定。網址裡的密碼會隱藏。 |
| `web set …` | 變更設定。`--mode` 可用 `temporary`、`fixed`、`local`；`--protocol` 可用 `auto`、`quic`、`http2`；`--custom-images` 可用 `disabled`、`create-only`、`create-and-switch`（見[自訂映像](../guide/web-access#custom-images)）。下次啟動時生效。 |
| `web token [--stdin\|--clear]` | 儲存或清除你自己的 Cloudflare Tunnel token。token 不能放在參數中。 |
| `web download` | 下載 cloudflared。執行即表示你接受 Cloudflare 的授權與服務條款。 |
| `web start` / `web stop` | 啟動瀏覽器存取並等到網址可用，或停止它。**`temporary` 模式每次啟動都會換新網址。** |
| `web url` | 顯示完整網址。請當成密碼保管。 |
| `web renew` | 更換網址裡的密碼，先前的網址立刻失效。 |

設定步驟請參閱[瀏覽器 AI](../guide/web-access)。

## Linux 與 macOS {#linux-and-macos}

程式名稱是 `gputw-mcp` 與 `gputw-mcp-cli`，沒有 `.exe`。`gputw-mcp-cli` 是指向 `gputw-mcp` 的連結，所以也可以執行 `gputw-mcp key …`。差異如下：

- 沒有「GPUtw MCP 管理」：`gputw-mcp` 必須加上參數，也不提供 `--keys`。
- 不提供 `key import-env`。
- `key command` 印出 POSIX shell 的指令，而不是 PowerShell 指令。
- `key add`、`key rotate` 與 `web token` 需要終端機或 `--stdin`。在 Windows 上沒有主控台時，它們會開啟視窗。
- `connections` 列出你的帳號的連線。

安裝方式與其他說明請參閱 [Linux 與 macOS](../guide/linux-macos)。
