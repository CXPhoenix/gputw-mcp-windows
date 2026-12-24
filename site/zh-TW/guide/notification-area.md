# 通知區域

MCP 用戶端連線期間，GPUtw MCP 會在 Windows 通知區域顯示一個圖示。同一個 Windows 工作階段的用戶端共用一個圖示，最後一個連線結束時，圖示會消失。若圖示收合，請展開工作列的「顯示隱藏的圖示」。

<figure class="doc-figure doc-figure--inline">
  <img src="/screenshots/tray-starting.png" alt="黃燈">
  <span>啟動中</span>
  <img src="/screenshots/tray-connected.png" alt="綠燈">
  <span>已連線</span>
</figure>

## 選單 {#the-menu}

在圖示上按右鍵開啟選單。

<figure class="doc-figure">

![通知區域選單](/screenshots/zh-TW/tray-menu.png)

<figcaption>通知區域選單</figcaption>
</figure>

| 狀態或動作 | 行為 |
| --- | --- |
| 黃燈 | MCP 伺服器正在啟動。 |
| 綠燈 | 官方伺服器已回覆 MCP 初始化。 |
| **金鑰：…** | 顯示這個連線使用的金鑰名稱；GPUtw 拒絕這支金鑰或接近到期日時會加註。 |
| **瀏覽器存取：開啟中…** | 只在[瀏覽器存取](./web-access)執行時出現。開啟「GPUtw MCP 管理」的對應分頁。 |
| **管理…** | 開啟「GPUtw MCP 管理」。 |
| **平台狀態：…** | 顯示 GPUtw 平台正常運作、效能降低或服務受影響。點選後開啟狀態頁。 |
| **平台公告 (N)** | 列出進行中的 GPUtw 平台公告。點選任一則開啟狀態頁。 |
| **關閉 GPUtw MCP** | 結束本套件啟動的所有本機 MCP 連線，並移除圖示。雲端 GPU 執行個體照常運作。 |
| **GPUtw MCP for Windows …** | 顯示目前使用的版本。有新版時會變成 **「更新到 …」**，點選後開始[更新](./getting-started#update)；可攜版 ZIP 則是 **「下載新版 …」**，點選後開啟下載頁。 |
| **檢查更新** | 立即查詢本程式的最新版本，以及 GitHub 和 npm 上的官方版本。 |
| **官方發行紀錄** | 開啟 GPUtw 的 GitHub Releases 頁面。 |

Windows 顯示語言為繁體中文時，選單與通知使用繁體中文，其他語言一律使用英文。

## 金鑰通知 {#key-notifications}

具名金鑰找不到或金鑰無效時會跳出通知；到期日前 14 天、3 天與當天也會各提醒一次。若連線的 `--key` 指定了不存在的金鑰，連線不會啟動；金鑰無效時連線仍會啟動，但帳號工具無法使用。

## 平台狀態與平台公告 {#platform-status-and-announcements}

擁有圖示的行程會在取得圖示時、之後每 10 分鐘，向 `api.gputw.ai` 讀取 GPUtw 平台狀態與平台公告。它不送出金鑰，也不跟隨轉址。

- 新的重要公告、平台狀態變差與恢復正常運作會以通知顯示。同時有多則時會合併成一則。
- 其他公告只列在選單中。
- 點選通知或選單項目，會依 Windows 顯示語言以繁體中文、日文或英文開啟狀態頁。

## 更新 {#upstream-updates}

MCP 連線期間，啟動器也會在背景檢查本程式與上游 GPUtw 專案的正式版本，每個 Windows 使用者每天最多一次。

- **「GPUtw MCP for Windows 有新版本」**：點選通知即可開始[更新](./getting-started#update)。在你確認之前，程式不會下載或安裝任何東西。可攜版 ZIP 則會開啟下載頁。
- **「GPUtw 有官方更新」**：GPUtw 發布了比這個套件更新的內容，之後會隨本程式的新版本提供。參閱[上游更新](../reference/upstream-updates)。

「GPUtw MCP 管理」的標題列會顯示目前使用的版本；有新版時，視窗上方還會出現 **「更新…」** 按鈕。
