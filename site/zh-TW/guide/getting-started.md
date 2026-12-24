# 快速開始

GPUtw MCP for Windows 是 GPUtw 官方 MCP 伺服器的可攜啟動器。MCP 用戶端連線時，Rust 啟動器會啟動伺服器，並提供一個通知區域圖示，讓你查看狀態、關閉伺服器及檢查更新。套件已內附官方伺服器與它使用的 Node.js 執行環境，不需要另外安裝任何東西。

本頁說明 Windows 版。其他系統請參閱 [Linux 與 macOS](./linux-macos)。

## 安裝 {#install}

1. 從 GitHub 最新發行版本下載 `GPUtw-MCP-windows-x64-setup.exe`。本站頂端的 **下載** 選單有連結。
2. 執行安裝程式。它會安裝到 `%LOCALAPPDATA%\Programs\GPUtw-MCP`，只供你的 Windows 帳號使用，不需要系統管理員權限，並在開始功能表加入 **「GPUtw MCP 管理」**。
3. 在最後一頁保留勾選 **「開啟『GPUtw MCP 管理』」**，管理視窗會引導你新增金鑰並連接 AI 工具。

::: tip 如果出現「Windows 已保護您的電腦」
安裝程式沒有程式碼簽章，所以 SmartScreen 可能會顯示警告。請比對它的 SHA-256 與發行說明中的值，相符再選 **「其他資訊」**，然後選 **「仍要執行」**。

```powershell
Get-FileHash .\GPUtw-MCP-windows-x64-setup.exe
```
:::

### 可攜版 ZIP {#portable-zip}

若不想安裝，請改為下載 `GPUtw-MCP-windows-x64.zip`。解壓縮並保留完整的 `GPUtw-MCP` 資料夾，放在只有你能寫入的位置（參閱[安全注意事項](./security)）。

::: warning 不要從暫存資料夾執行
若直接從 ZIP 或暫存資料夾執行啟動器，「GPUtw MCP 管理」會顯示警告，且不讓你複製登錄指令。請先把整個資料夾解壓縮到固定位置。
:::

### 更新 {#update}

有新版本時，GPUtw MCP 會顯示通知。你可以點選通知、選擇通知區域選單的 **「更新到 …」**，或按「GPUtw MCP 管理」中的 **「更新…」**。確認後，GPUtw MCP 會下載安裝程式、檢查簽章並執行，完成後重新開啟「GPUtw MCP 管理」。

你也可以自行下載並執行新版的安裝程式，例如使用可攜版 ZIP，或目前的版本還沒有 **「更新…」** 按鈕時。

安裝程式會在同一個資料夾更新程式，所以 AI 工具不必重新登錄，金鑰也會保留。如果 GPUtw MCP 正在使用中，安裝程式會先詢問，再停止本機連線；完成後請重新開啟 AI 工具。雲端 GPU 執行個體會繼續執行。

如果你原本使用可攜版 ZIP，安裝後的路徑不同，請重新將啟動器登錄到 AI 工具。

### 解除安裝 {#uninstall}

在 Windows 開啟 **「設定」** > **「應用程式」** > **「已安裝的應用程式」**，解除安裝 **GPUtw MCP for Windows**。以下項目會保留：

- 具名金鑰與專案中的 Skill 副本。若也要刪除金鑰，請先在「GPUtw MCP 管理」中移除。
- AI 工具中的登錄。請執行 `codex mcp remove gputw`、`claude mcp remove --scope user gputw` 或 `agy mcp remove gputw` 移除。
- 啟動器自己的資料，位於 `%LOCALAPPDATA%\GPUtw-MCP`：金鑰名稱與日期、Skill 專案清單及狀態快取。移除金鑰後即可刪除這個資料夾。

## 登錄到 AI 工具 {#register-with-your-ai-tool}

「GPUtw MCP 管理」的 **「連接到 AI 工具…」** 會顯示登錄指令。若要手動登錄，請開啟 PowerShell 並切換到程式資料夾；使用可攜版 ZIP 時，請改為切換到解壓縮後的資料夾。

```powershell
cd "$env:LOCALAPPDATA\Programs\GPUtw-MCP"
```

接著將啟動器登錄到你使用的 AI 工具。

Codex：

```powershell
codex mcp add gputw '--' (Join-Path $PWD 'gputw-mcp.exe') --stdio
```

Claude Code：

```powershell
claude mcp add --scope user gputw '--' (Join-Path $PWD 'gputw-mcp.exe') --stdio
```

Antigravity CLI（`agy`）：

```powershell
agy mcp add gputw '--' (Join-Path $PWD 'gputw-mcp.exe') --stdio
```

要確認登錄結果，請執行 `codex mcp get gputw`、`claude mcp get gputw` 或 `agy mcp list`。

Claude Code 不會覆寫既有的登錄。要更換路徑或金鑰時，請先執行 `claude mcp remove --scope user gputw`，再重新登錄。`--scope user` 讓所有資料夾都能使用這個伺服器。

重新開啟 AI 工具，請它透過 `list-gpus` 查詢公開 GPU 目錄。

若使用其他支援 stdio 的 MCP 用戶端，請將命令設為 `gputw-mcp.exe` 的完整路徑，並以 `--stdio` 作為參數。

## 開啟「GPUtw MCP 管理」 {#open-gputw-mcp-manager}

從開始功能表開啟 **「GPUtw MCP 管理」**，或點兩下 `gputw-mcp.exe`。「金鑰」分頁列出你的金鑰及正在使用它們的連線；「Skill」分頁可將 GPUtw Skill 安裝到專案；「瀏覽器 AI」分頁可為瀏覽器裡的 AI 產生網址。

<figure class="doc-figure">

![「GPUtw MCP 管理」的「金鑰」分頁](/screenshots/zh-TW/manager-keys.png)

<figcaption>「GPUtw MCP 管理」的「金鑰」分頁</figcaption>
</figure>

管理視窗會引導你完成前幾個步驟：

1. **新增金鑰**：按 **「新增金鑰…」**，貼上在 GPUtw 建立的金鑰。
2. **連接到 AI 工具**：按 **「連接到 AI 工具…」**，在 PowerShell 執行登錄指令。
3. **試用**：重新開啟 AI 工具，請它列出你的 GPUtw 執行個體。

公開目錄可免金鑰查詢。帳號專用工具需要金鑰：參閱 [API 金鑰](./api-keys)。

## 下一步 {#next-steps}

- [API 金鑰](./api-keys)：具名金鑰、預設金鑰，以及連線會使用哪一支金鑰。
- [GPUtw Skill](./skill)：讓你的 AI 助理學會使用 GPUtw。
- [瀏覽器 AI](./web-access)：給 claude.ai、ChatGPT 等 AI 使用的網址。
- [通知區域](./notification-area)：圖示與選單顯示的內容。
