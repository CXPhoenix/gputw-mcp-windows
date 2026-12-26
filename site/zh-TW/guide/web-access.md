# 瀏覽器 AI（MCP 網址）

claude.ai、ChatGPT 這類在瀏覽器裡使用的 AI 無法啟動你電腦上的程式，只能連到一個網址。**瀏覽器存取**會把 GPUtw 官方 MCP 伺服器放到網址後面，讓它們使用。

本頁以 Windows 的「GPUtw MCP 管理」說明。Linux 與 macOS 以[命令列](./linux-macos#web-access)提供相同的功能。

::: warning 請把網址當成密碼保管
網址裡有一段隨機密碼。拿到完整網址的人就能使用背後的金鑰，包括開啟會計費的 GPU。請使用權限盡量小的[具名金鑰](./api-keys)，不需要時就停止瀏覽器存取。
:::

## 選擇網址 {#choose-a-url}

| 選項 | 網址 | 適合 |
| --- | --- | --- |
| **臨時網址** | Cloudflare 免費 Tunnel，不需要帳號。**每次啟動都會變。** | 先試用看看。 |
| **固定網址** | 你自己的 Cloudflare Tunnel，網址不變。 | 長期使用，以及 Claude。 |
| **只限這台電腦** | `http://127.0.0.1:47820/…`，不使用 Tunnel | 這台電腦上的程式，或你自己的反向代理。網頁版 AI 連不到。 |

<figure class="doc-figure">

![GPUtw MCP 管理的「瀏覽器 AI」分頁](/screenshots/zh-TW/manager-web.png)

<figcaption>GPUtw MCP 管理的「瀏覽器 AI」分頁</figcaption>
</figure>

## 臨時網址 {#temporary-url}

1. 開啟「GPUtw MCP 管理」，切到**瀏覽器 AI**分頁，選擇**臨時網址**。
2. 選擇金鑰，按**啟動**。第一次使用時，會詢問是否下載 Cloudflare 的 `cloudflared`。
3. 等狀態顯示網址可以使用，通常在半分鐘內。太早把網址交給 AI 工具，它可能會記住連線失敗的結果一段時間。
4. 按**複製網址**，再[加入 AI 工具](#add-the-url)。

::: danger 每次都必須更換網址
每次啟動都會產生新網址，舊網址隨即失效。按過**停止**、重新開機或更新程式之後再啟動也一樣。每次都要到 AI 工具換成新的網址；不想每次更換，請改用固定網址。
:::

2026 年 11 月起，許多使用 `trycloudflare.com` 網址的 Claude 連接器無法連線，Anthropic [正在追蹤這個問題](https://github.com/anthropics/claude-ai-mcp/issues/1214)。Claude 請使用固定網址。Cloudflare 也不保證免費 Tunnel 的可用時間。

## 固定網址 {#fixed-url}

你需要 Cloudflare 帳號，以及由 Cloudflare 代管的網域。

1. 在 Cloudflare 控制台建立類型為 **Cloudflared** 的 Tunnel，複製 token，或複製含有 token 的安裝指令。不需要執行那行指令。
2. 為 Tunnel 新增 public hostname，例如 `mcp.example.com`，Service 填 `http://127.0.0.1:47820`。如果在管理視窗改了本機 port，這裡也要一起改。
3. 在管理視窗選擇**固定網址**，填入 hostname，按 **設定…** 貼上 token。token 存放在 Windows 認證管理員。
4. 按**啟動**，等狀態顯示網址可以使用，再[加入 AI 工具](#add-the-url)。

<figure class="doc-figure">

![固定網址的設定](/screenshots/zh-TW/manager-web-fixed.png)

<figcaption>固定網址的設定</figcaption>
</figure>

Cloudflare 必須放行 AI 服務。如果連線被擋下，請檢查該網域的 **Security > Settings > Bot traffic**，也不要在這個 hostname 前面加上 Cloudflare Access 登入。

### Protocol {#protocol}

| Protocol | 連到 Cloudflare 的方式 |
| --- | --- |
| `auto` | 先用 QUIC，不通再用 HTTP/2。預設值。 |
| `quic` | 只用 QUIC，經由 UDP 7844。 |
| `http2` | 只用 HTTP/2，經由 TCP 7844。網路封鎖 UDP 時可以試試。 |

### 本機 port {#local-port}

如果 port 47820 被占用，臨時網址會自動改用其他可用的 port。其他選項不會自動更換，因為 port 就寫在網址或 Cloudflare 的 Service 裡；管理視窗會建議一個可用的 port。

## 把網址加入 AI 工具 {#add-the-url}

各家的選單與方案限制時常變動，畫面可能與這裡不同。

- **Claude**：開啟[連接器](https://claude.ai/customize/connectors)，選擇 **Add custom connector**，貼上網址，登入方式選 **No sign-in**。連接器的網址不能修改；網址換了，就要移除連接器再重新新增。
- **ChatGPT**：開啟 [Plugins](https://chatgpt.com/plugins)，新增自訂 MCP 伺服器，貼上網址，驗證方式選 **No authentication**。能否使用取決於你的方案與工作區。
- **其他服務**：傳輸方式選 Streamable HTTP，不使用驗證。

完成後，請 AI 呼叫 `list-gpus` 試試。

## 網址開放哪些功能 {#what-the-url-offers}

除了兩個工具，官方工具都能使用。不開放的是 `upload-to-vault`（能讀取這台電腦上你的任何檔案）和 `exec-in-instance`（容器內的 root shell）。GPUtw 日後新增的工具，在檢查過之前也不會開放。

瀏覽器存取只使用具名金鑰，不會使用使用者環境變數 `GPUTW_API_KEY`。沒有預設金鑰時，只能查詢公開目錄。

超過 50 秒的要求會回報為仍在處理，因為 AI 服務不會一直等。GPUtw 那邊會繼續執行，請讓 AI 查詢狀態。

### 自訂映像 {#custom-images}

AI 可以用 `customImage` 在你的 GPUtw 帳號下執行任何容器映像與任何指令。瀏覽器存取預設會拒絕，除非你在**自訂映像**或用 `gputw-mcp-cli web set --custom-images` 允許：

| 選項 | 命令列 | AI 可以做的事 |
| --- | --- | --- |
| **不允許**（預設） | `disabled` | 不能使用自訂映像。 |
| **只允許用來建立新的執行個體** | `create-only` | 用自訂映像建立執行個體。 |
| **允許建立，也允許更換現有執行個體的映像** | `create-and-switch` | 另外可以更換現有執行個體的映像。`/vault` 以外的內容都會清除。 |

這個選擇會存下來，從下次啟動開始生效，而且適用於所有持有網址的人。不需要時請改回**不允許**。0.6.1 以前一律可以用自訂映像建立執行個體；更新後要在這裡允許才能使用。

私有 registry 的密碼（`registryAuth`）一律拒絕，因為它會經過 AI 服務。私有映像請用這台電腦上的 AI 工具部署，它們不受這個設定影響。

這個設定只管 `customImage`。GPUtw 範本也可以用映像名稱指定，而 GPUtw 是否只接受自己的範本，目前尚未確認。因此它不能取代權限較小的金鑰。

## 停止，或更換外洩的網址 {#stop-or-replace}

關閉管理視窗後，瀏覽器存取仍會繼續。按**停止**、在[通知區域](./notification-area)選**關閉 GPUtw MCP**、登出 Windows 或更新程式都會結束它。它不會自動啟動。

如果網址可能外洩，請按**更換網址密碼…**，先前的網址會立刻失效。

## 無法使用時 {#troubleshooting}

| 問題 | 處理方式 |
| --- | --- |
| 網址還沒有通到這裡 | 使用固定網址時，請核對 Cloudflare 上的 Service 是否與管理視窗顯示的相同。 |
| 無法連上 Cloudflare Tunnel | 把 protocol 改成 `http2`，或換一個網路。 |
| Cloudflare 不接受 Tunnel token | 重新複製 token。在 Cloudflare 更換 token 之後，舊的就不能用了。 |
| 本機 port 已被其他程式使用 | 改用訊息建議的 port。使用固定網址時，Cloudflare 上的 Service 也要一起改。 |

**開啟記錄檔**會顯示瀏覽器存取與 cloudflared 的訊息，網址裡的密碼已經移除。[命令列](../reference/cli#web-access)也提供相同的功能。
