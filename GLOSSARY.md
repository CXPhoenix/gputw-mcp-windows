# GPUtw MCP for Windows

The launcher that runs the official GPUtw MCP server for MCP clients, holds the user's GPUtw API keys and installs the GPUtw Skill into projects. On Windows, it also tells the user about the launcher and the GPUtw platform through the notification area. On Linux and macOS, it has only a command line.

## Connection

**連線狀態** (Connection status):
Whether the local MCP server behind one MCP client is starting or ready; shown on Windows as the yellow or green tray icon.
_Avoid_: Server 狀態, 伺服器狀態

## Updates

**新版本** (App update):
A release of this launcher newer than the one running. The user can install it.
_Avoid_: 官方更新

**官方更新** (Upstream update):
A GPUtw release newer than the one this package bundles. The user gets it only with a later launcher release.
_Avoid_: 新版本

## Keys

**金鑰** (API key):
A GPUtw API key (`gputw_live_…`) that lets the MCP server act on one GPUtw account with that key's scopes.
_Avoid_: token, 密鑰

**具名金鑰** (Named key):
A **金鑰** the launcher stores under a user-chosen name, so that different MCP clients can use different accounts or scopes, and a rotated key can replace the old one under the same name.
_Avoid_: profile, 帳號

**預設金鑰** (Default key):
The **具名金鑰** used by an MCP client that does not name one.

**到期日** (Expiry date):
The date after which GPUtw stops accepting a **金鑰**; a key may have none.
_Avoid_: 有效期限

**金鑰無效** (Rejected key):
A **金鑰** that GPUtw currently refuses. The reason is unknown: it may have expired, been revoked, or the platform may be failing. Not the same as having passed its **到期日**.
_Avoid_: 金鑰過期 (when the reason is not known)

## Web access

**瀏覽器存取** (Web access):
The mode in which the launcher offers the MCP server under an **MCP 網址** instead of over stdio, for AI assistants that run in a browser.
_Avoid_: 遠端 MCP, 分享

**MCP 網址** (MCP URL):
The address that a browser AI is given. It contains the **網址密碼**.
_Avoid_: 端點, endpoint

**網址密碼** (URL secret):
The random part of the **MCP 網址**. Whoever knows it can use the key behind the URL.
_Avoid_: token, 金鑰

**臨時網址** (Temporary URL):
An **MCP 網址** from a free Cloudflare tunnel. Every start creates another one.
_Avoid_: 免費網址, quick tunnel (in the interface)

**固定網址** (Fixed URL):
An **MCP 網址** on a hostname of the user's own Cloudflare tunnel.
_Avoid_: 永久網址

**Tunnel token**:
What cloudflared needs to run the user's own Cloudflare tunnel. Not a **金鑰**.
_Avoid_: 金鑰

## Platform

**平台狀態** (Platform status):
The operating state of the GPUtw platform as a whole and of each of its services (GPU instances, deployment, SSH, vault, overseas site), as published on status.gputw.ai.
_Avoid_: Server 狀態, 系統狀態

**平台公告** (Platform announcement):
A notice GPUtw publishes on status.gputw.ai, such as maintenance, an incident or news. It is *active* while it is in effect, and *history* afterwards.
_Avoid_: 通知, 事件

**重要公告** (Important announcement):
A **平台公告** that GPUtw has marked important.

## Skill

**Skill**:
GPUtw's official knowledge pack that teaches an AI assistant how to use GPUtw, at the version this package pins.
_Avoid_: 技能包, plugin

**Skill 副本** (Installed skill):
A copy of the **Skill** that this launcher placed in a project folder for one or more AI assistants, and that it can therefore update. A copy the user cloned themselves is not one.
_Avoid_: 安裝的 skill (when it could be a user's own clone)

**本地修改** (Local change):
A file in a **Skill 副本** that differs from what the launcher installed there. An update keeps it.
_Avoid_: 衝突

**釘選** (Pinned):
A **Skill 副本** that bulk updates skip; only an update aimed at its project changes it.
_Avoid_: 鎖定, 凍結

**比套件新** (Newer than package):
A **Skill 副本** that a newer package placed, so the running package's **Skill** is older. Updates leave it alone; only an explicit downgrade of that one project takes it back.
_Avoid_: 最新, 衝突
