//! Every user-facing string, in Traditional Chinese and English.

use crate::lang::{self, Lang};
use crate::package::by_system;

/// Texts that name something only Windows has get another wording for the other systems.
const fn or_unix(windows: &'static str, unix: &'static str) -> &'static str {
    by_system(windows, unix, unix)
}

macro_rules! texts {
    ($($field:ident: $zh:expr, $en:expr;)*) => {
        /// User-facing strings for one interface language.
        pub struct Text {
            $(pub $field: &'static str,)*
        }

        /// Traditional Chinese strings.
        pub const ZH: Text = Text { $($field: $zh,)* };

        /// English strings.
        pub const EN: Text = Text { $($field: $en,)* };

        impl Text {
            /// Every field name with its text, for consistency checks.
            pub fn entries(&self) -> Vec<(&'static str, &'static str)> {
                vec![$((stringify!($field), self.$field),)*]
            }
        }
    };
}

texts! {
    tray_connected: "MCP 已連線", "MCP connected";
    tray_connecting: "MCP 連線中", "MCP connecting";
    menu_check_updates: "檢查更新", "Check for updates";
    menu_release_notes: "官方發行紀錄", "Upstream release notes";
    menu_app_version: "GPUtw MCP for Windows {version}", "GPUtw MCP for Windows {version}";
    menu_app_download: "下載新版 {latest}（目前版本 {version}）…", "Download version {latest} (current: {version})…";
    menu_app_update: "更新到 {latest}（目前版本 {version}）…", "Update to {latest} (current: {version})…";
    menu_exit: "關閉 GPUtw MCP", "Stop GPUtw MCP";
    update_check_failed: "無法檢查更新", "Could not check for updates";
    update_try_later: "請稍後再試。", "Try again later.";
    update_pins_unreadable: "無法讀取套件內的版本資料。", "Could not read the bundled version data.";
    update_app_available: "GPUtw MCP for Windows 有新版本", "New version of GPUtw MCP for Windows";
    update_app_click: "點選這則通知以取得新版本。", "Click this notification to get it.";
    update_available: "GPUtw 有官方更新", "GPUtw upstream update available";
    update_versions: "版本資訊", "Version information";
    update_app_label: "本程式", "This app";
    update_repo_label: "官方專案", "Official project";
    update_mcp_label: "官方 MCP", "Official MCP";
    update_latest: "{label} {version}（最新版）", "{label} {version} (latest)";
    update_newer: "{label} {version}，上游 {latest}", "{label} {version}, upstream {latest}";
    update_app_newer: "{label} {version}，最新發行版本 {latest}", "{label} {version}, latest release {latest}";
    update_unknown: "{label} {version}，無法查詢", "{label} {version}, could not check";
    secret_argument: or_unix("金鑰不能放在命令列參數。請改用 gputw-mcp-cli key add <名稱>，或在「GPUtw MCP 管理」新增金鑰。", "金鑰不能放在命令列參數。請改用 gputw-mcp-cli key add <名稱>。"), or_unix("Do not pass an API key as a command-line argument. Use gputw-mcp-cli key add <name>, or add the key in GPUtw MCP Manager.", "Do not pass an API key as a command-line argument. Use gputw-mcp-cli key add <name>.");
    use_cli: "金鑰與 Skill 指令請改用同一個資料夾裡的 gputw-mcp-cli.exe，例如：\ngputw-mcp-cli key list", "Run key and skill commands with gputw-mcp-cli.exe from the same folder, for example:\ngputw-mcp-cli key list";
    cli_no_stdio: or_unix("gputw-mcp-cli.exe 不提供 MCP 連線。請在 MCP 用戶端把命令設為 gputw-mcp.exe，參數為 --stdio。", "gputw-mcp-cli 不提供 MCP 連線。請在 MCP 用戶端把命令設為 gputw-mcp，參數為 --stdio。"), or_unix("gputw-mcp-cli.exe does not serve MCP. Set the MCP client command to gputw-mcp.exe with the --stdio argument.", "gputw-mcp-cli does not serve MCP. Set the MCP client command to gputw-mcp with the --stdio argument.");
    gui_usage: or_unix("用法：gputw-mcp.exe --stdio [--key <名稱>] | --keys | --version | --check-updates", "用法：gputw-mcp --stdio [--key <名稱>] | --web | --version | --check-updates\n管理金鑰、Skill 與瀏覽器存取：gputw-mcp-cli"), or_unix("Usage: gputw-mcp.exe --stdio [--key <name>] | --keys | --version | --check-updates", "Usage: gputw-mcp --stdio [--key <name>] | --web | --version | --check-updates\nTo manage keys, the Skill and web access: gputw-mcp-cli");
    cli_usage: "用法：gputw-mcp-cli [--json] <指令>\n\n  key list [--check]\n  key add <名稱> [--expires <yyyy-mm-dd>|never] [--default] [--stdin] [--no-check]\n  key rotate <名稱> [--expires <yyyy-mm-dd>|never] [--default] [--stdin] [--no-check]\n  key rename <舊名稱> <新名稱>\n  key remove <名稱> [--yes]\n  key default [<名稱>|--clear]\n  key check [<名稱>|--all]\n  key expires <名稱> <yyyy-mm-dd>|never\n  key command [<名稱>] [--client codex|claude|agy|json]\n  key resolve [--key <名稱>]\n  key import-env [--name <名稱>] [--remove-env] [--no-check]\n  skill install <專案資料夾> [--agent claude,codex,gemini]\n  skill update <專案資料夾> [--force <檔案>]… [--force-all] [--downgrade]\n  skill update --all [--force-all]\n  skill status [<專案資料夾>]\n  skill diff <專案資料夾> [<檔案>]\n  skill pin <專案資料夾>\n  skill unpin <專案資料夾>\n  skill list\n  connections\n  web status|start|stop|url|renew|download\n  web set [--mode temporary|fixed|local] [--key <名稱>|--default-key] [--hostname <hostname>] [--protocol auto|quic|http2] [--port <port>] [--custom-images disabled|create-only|create-and-switch]\n  web token [--stdin|--clear]\n  --version", "Usage: gputw-mcp-cli [--json] <command>\n\n  key list [--check]\n  key add <name> [--expires <yyyy-mm-dd>|never] [--default] [--stdin] [--no-check]\n  key rotate <name> [--expires <yyyy-mm-dd>|never] [--default] [--stdin] [--no-check]\n  key rename <old-name> <new-name>\n  key remove <name> [--yes]\n  key default [<name>|--clear]\n  key check [<name>|--all]\n  key expires <name> <yyyy-mm-dd>|never\n  key command [<name>] [--client codex|claude|agy|json]\n  key resolve [--key <name>]\n  key import-env [--name <name>] [--remove-env] [--no-check]\n  skill install <project-folder> [--agent claude,codex,gemini]\n  skill update <project-folder> [--force <file>]… [--force-all] [--downgrade]\n  skill update --all [--force-all]\n  skill status [<project-folder>]\n  skill diff <project-folder> [<file>]\n  skill pin <project-folder>\n  skill unpin <project-folder>\n  skill list\n  connections\n  web status|start|stop|url|renew|download\n  web set [--mode temporary|fixed|local] [--key <name>|--default-key] [--hostname <hostname>] [--protocol auto|quic|http2] [--port <port>] [--custom-images disabled|create-only|create-and-switch]\n  web token [--stdin|--clear]\n  --version";
    status_unchecked: "未檢查", "Not checked";
    status_valid: "有效", "Valid";
    status_forbidden: "權限不足", "Missing permission";
    status_rejected: "金鑰無效", "Rejected";
    status_expired: "已過到期日", "Past expiry date";
    status_expiring: "{days} 天後到期", "Expires in {days} days";
    status_expires_today: "今天到期", "Expires today";
    key_not_found: "找不到金鑰「{name}」。", "Key “{name}” was not found.";
    key_exists: or_unix("已經有名為「{name}」的金鑰。要換成新的金鑰，請用「更換金鑰」或 key rotate。", "已經有名為「{name}」的金鑰。要換成新的金鑰，請用 gputw-mcp-cli key rotate {name}。"), or_unix("A key named “{name}” already exists. Use Replace key or key rotate to change it.", "A key named “{name}” already exists. Use gputw-mcp-cli key rotate {name} to change it.");
    vault_unavailable: by_system("無法使用 Windows 認證管理員。若在 AI 工具的沙箱中執行，請改在一般終端機或管理視窗操作。", "無法使用 macOS 鑰匙圈：它已鎖定、沒有取得許可，或這個環境不能詢問你。請在一般終端機操作，或在 MCP 用戶端設定 GPUTW_API_KEY。", "無法使用金鑰儲存服務（Secret Service，例如 GNOME 鑰匙圈或 KWallet）：這個環境沒有這項服務，或它尚未解鎖。請在桌面環境操作，或在 MCP 用戶端設定 GPUTW_API_KEY。"), by_system("Windows Credential Manager is unavailable. If you are inside an AI tool's sandbox, use a regular terminal or the manager window instead.", "The macOS Keychain is unavailable: it is locked, permission was denied, or you cannot be asked here. Use a regular terminal, or set GPUTW_API_KEY in the MCP client.", "The Secret Service (such as GNOME Keyring or KWallet) is unavailable: there is none here, or it is locked. Use a desktop session, or set GPUTW_API_KEY in the MCP client.");
    source_flag: "--key 參數", "--key argument";
    source_client_env: "用戶端的 GPUTW_API_KEY", "GPUTW_API_KEY from the client";
    source_default: "預設金鑰", "Default key";
    source_registry: "使用者環境變數 GPUTW_API_KEY", "GPUTW_API_KEY user variable";
    source_none: "無（只能查詢公開目錄）", "None (public catalog only)";
    key_missing_refuse: "找不到具名金鑰「{name}」，連線沒有啟動。請執行 gputw-mcp-cli key add {name} 新增這支金鑰，再重新連線。若 MCP 用戶端在沙箱中以另一個帳號啟動本程式，它看不到你的金鑰，請改在用戶端設定 GPUTW_API_KEY。", "Named key “{name}” was not found, so the connection did not start. Run gputw-mcp-cli key add {name} to add it, then reconnect. If the MCP client starts this program in a sandbox under another account, it cannot see your keys; set GPUTW_API_KEY in the client instead.";
    key_unreadable_refuse: by_system("無法從 Windows 認證管理員讀取金鑰「{name}」（{error}），連線沒有啟動。若 MCP 用戶端在沙箱中啟動本程式，請改在用戶端設定 GPUTW_API_KEY。", "無法從 macOS 鑰匙圈讀取金鑰「{name}」（{error}），連線沒有啟動。請允許 gputw-mcp 讀取它，或在用戶端設定 GPUTW_API_KEY。", "無法從金鑰儲存服務（Secret Service）讀取金鑰「{name}」（{error}），連線沒有啟動。若這個環境沒有這項服務，請在用戶端設定 GPUTW_API_KEY。"), by_system("Could not read key “{name}” from Windows Credential Manager ({error}), so the connection did not start. If the MCP client starts this program in a sandbox, set GPUTW_API_KEY in the client instead.", "Could not read key “{name}” from the macOS Keychain ({error}), so the connection did not start. Allow gputw-mcp to read it, or set GPUTW_API_KEY in the client.", "Could not read key “{name}” from the Secret Service ({error}), so the connection did not start. If there is none here, set GPUTW_API_KEY in the client.");
    menu_manage: "管理…", "Manage…";
    tray_key_named: "金鑰：{name}", "Key: {name}";
    tray_key_named_state: "金鑰：{name}（{state}）", "Key: {name} ({state})";
    tray_key_client_env: "金鑰：用戶端設定的 GPUTW_API_KEY", "Key: GPUTW_API_KEY from the client";
    tray_key_registry: "金鑰：使用者環境變數 GPUTW_API_KEY", "Key: GPUTW_API_KEY user variable";
    tray_key_none: "金鑰：未設定（只能查詢公開目錄）", "Key: none (public catalog only)";
    invalid_key_name: "金鑰名稱只能用小寫英文字母、數字、底線和連字號，以字母或數字開頭，最多 32 個字元。", "Key names use lowercase letters, digits, underscores and hyphens, start with a letter or digit, and have at most 32 characters.";
    notice_key_missing_title: "找不到金鑰「{name}」", "Key “{name}” not found";
    notice_key_missing_body: or_unix("MCP 連線沒有啟動。請執行 gputw-mcp-cli key add {name}，或在 GPUtw MCP 管理新增這支金鑰。", "MCP 連線沒有啟動。請執行 gputw-mcp-cli key add {name}。"), or_unix("The MCP connection did not start. Run gputw-mcp-cli key add {name}, or add the key in GPUtw MCP Manager.", "The MCP connection did not start. Run gputw-mcp-cli key add {name}.");
    notice_key_unreadable_body: or_unix("無法讀取這支金鑰，MCP 連線沒有啟動。請在 GPUtw MCP 管理檢查金鑰「{name}」，必要時用「更換金鑰」重新輸入。", "無法讀取這支金鑰，MCP 連線沒有啟動。必要時執行 gputw-mcp-cli key rotate {name} 重新輸入。"), or_unix("The key could not be read, so the MCP connection did not start. Check key “{name}” in GPUtw MCP Manager, and use Replace key to enter it again if needed.", "The key could not be read, so the MCP connection did not start. If needed, run gputw-mcp-cli key rotate {name} to enter it again.");
    notice_default_key_skipped: "這是預設金鑰，所以這次連線沒有使用金鑰，帳號工具無法使用。", "It is the default key, so this connection uses no key, and account tools will not work.";
    notice_vault_title: "無法讀取金鑰「{name}」", "Cannot read key “{name}”";
    notice_vault_body: by_system("這個環境無法使用 Windows 認證管理員，例如 AI 工具的沙箱。請在 MCP 用戶端設定 GPUTW_API_KEY。", "這個環境無法使用 macOS 鑰匙圈，或沒有取得許可。請在 MCP 用戶端設定 GPUTW_API_KEY。", "這個環境沒有可用的金鑰儲存服務（Secret Service），或它尚未解鎖。請在 MCP 用戶端設定 GPUTW_API_KEY。"), by_system("Windows Credential Manager is unavailable here, for example inside an AI tool's sandbox. Set GPUTW_API_KEY in the MCP client.", "The macOS Keychain is unavailable here, or permission was denied. Set GPUTW_API_KEY in the MCP client.", "There is no usable Secret Service here, or it is locked. Set GPUTW_API_KEY in the MCP client.");
    notice_key_rejected_title: "金鑰「{name}」無效", "Key “{name}” was rejected";
    notice_key_rejected_body: or_unix("GPUtw 拒絕了這支金鑰，可能已過期、被撤銷或平台暫時異常。連線仍會啟動，但帳號工具無法使用。請在 GPUtw MCP 管理更換金鑰。", "GPUtw 拒絕了這支金鑰，可能已過期、被撤銷或平台暫時異常。連線仍會啟動，但帳號工具無法使用。請用 gputw-mcp-cli key rotate 更換金鑰。"), or_unix("GPUtw rejected this key. It may have expired or been revoked, or the platform may be failing. The connection still starts, but account tools will not work. Replace the key in GPUtw MCP Manager.", "GPUtw rejected this key. It may have expired or been revoked, or the platform may be failing. The connection still starts, but account tools will not work. Replace the key with gputw-mcp-cli key rotate.");
    notice_key_expired_title: "金鑰「{name}」已過到期日", "Key “{name}” is past its expiry date";
    notice_key_expired_body: or_unix("到期日為 {date}。請在 GPUtw MCP 管理更換金鑰。", "到期日為 {date}。請用 gputw-mcp-cli key rotate 更換金鑰。"), or_unix("Its expiry date was {date}. Replace the key in GPUtw MCP Manager.", "Its expiry date was {date}. Replace the key with gputw-mcp-cli key rotate.");
    notice_key_expiring_title: "金鑰「{name}」即將到期", "Key “{name}” expires soon";
    notice_key_expiring_body: "到期日為 {date}（{days} 天後）。請及早在 GPUtw 建立新金鑰並更換。", "Its expiry date is {date} (in {days} days). Create a new key on GPUtw and replace it in time.";
    notice_key_today_title: "金鑰「{name}」今天到期", "Key “{name}” expires today";
    notice_key_today_body: "到期日為 {date}。請盡快更換金鑰。", "Its expiry date is {date}. Replace the key as soon as possible.";
    button_ok: "確定", "OK";
    button_cancel: "取消", "Cancel";
    button_save: "儲存", "Save";
    secret_prompt_title: "輸入金鑰", "Enter API key";
    secret_prompt_label: "貼上「{name}」的金鑰。金鑰不會顯示在畫面上。", "Paste the API key for “{name}”. It will not be shown.";
    key_entered: "已輸入：{summary}（{count} 字元）", "Entered: {summary} ({count} characters)";
    key_input_invalid: "金鑰只能包含英文字母、數字與符號，不能有空白。", "An API key contains only letters, digits and symbols, without spaces.";
    cli_no_keys: "還沒有具名金鑰。執行 gputw-mcp-cli key add <名稱> 新增一支。", "No named keys yet. Run gputw-mcp-cli key add <name> to add one.";
    cli_list_header: "名稱 | 預設 | 到期日 | 狀態 | 金鑰結尾 | 使用中", "Name | Default | Expiry date | Status | Key ending | In use";
    cli_default_mark: "預設", "default";
    never_expires: "不會到期", "Never";
    cli_needs_terminal: "這裡沒有終端機可以輸入。請在終端機執行，或用 --stdin 傳入。", "There is no terminal to ask on. Run this in a terminal, or pass the value with --stdin.";
    cli_key_added: "已新增金鑰「{name}」（結尾 {tail}）。", "Added key “{name}” (ending {tail}).";
    cli_key_rotated: "已更換金鑰「{name}」（結尾 {tail}）。到期日與檢測紀錄已重設。", "Replaced key “{name}” (ending {tail}). Its expiry date and check history were reset.";
    cli_key_rejected_not_saved: "GPUtw 拒絕了這支金鑰，所以沒有儲存。請確認貼上的是正確的金鑰；若仍要儲存，請加上 --no-check。", "GPUtw rejected this key, so it was not saved. Check that you pasted the right key, or add --no-check to save it anyway.";
    cli_saved_unchecked: "無法連線 GPUtw，金鑰已儲存，狀態為「未檢查」。之後可執行 gputw-mcp-cli key check {name}。", "Could not reach GPUtw. The key was saved but not checked. Run gputw-mcp-cli key check {name} later.";
    cli_hint_default: "還沒有預設金鑰，沒有指定 --key 的連線不會使用「{name}」。要設為預設請執行 gputw-mcp-cli key default {name}。", "No default key is set, so connections without --key will not use “{name}”. Run gputw-mcp-cli key default {name} to make it the default.";
    cli_bad_date: "到期日格式應為 yyyy-mm-dd 或 never。", "Use yyyy-mm-dd or never for the expiry date.";
    cli_cancelled: "已取消。", "Cancelled.";
    cli_enter_secret: "貼上「{name}」的金鑰（不會顯示），按 Enter 完成：", "Paste the API key for “{name}” (hidden), then press Enter: ";
    cli_extra_arguments: "多了無法辨識的參數：{argument}", "Unexpected argument: {argument}";
    cli_missing_value: "{flag} 需要一個值。", "{flag} needs a value.";
    cli_unknown_flag: "不認得的選項：{flag}", "Unknown option: {flag}";
    cli_missing_name: "請指定金鑰名稱。", "Specify a key name.";
    cli_no_connections: "目前沒有連線。", "No active connections.";
    cli_connections_header: "PID | 用戶端 | 金鑰 | 來源 | 開始時間", "PID | Client | Key | Source | Started";
    unknown_client_name: "未知", "Unknown";
    cli_renamed: "已將金鑰「{old}」改名為「{new}」。", "Renamed key “{old}” to “{new}”.";
    cli_rename_update_clients: "用 --key {old} 登錄的 MCP 用戶端要改成 --key {new}，否則下次連線會被拒絕。", "Change MCP clients registered with --key {old} to --key {new}; otherwise their next connection will be refused.";
    cli_rename_active: "目前有 {count} 個連線使用 --key {old}。", "{count} active connections use --key {old}.";
    cli_confirm_remove: "要從這台電腦移除金鑰「{name}」嗎？GPUtw 上的金鑰仍然有效。[y/N] ", "Remove key “{name}” from this computer? It stays valid on GPUtw. [y/N] ";
    cli_remove_needs_yes: "沒有互動式主控台，請加上 --yes 確認移除。", "No interactive console; add --yes to confirm the removal.";
    cli_removed: "已從這台電腦移除金鑰「{name}」。GPUtw 上的金鑰仍然有效，要停用請到 GPUtw 撤銷。", "Removed key “{name}” from this computer. It stays valid on GPUtw; revoke it there to disable it.";
    cli_removed_default: "移除的是預設金鑰。執行 gputw-mcp-cli key default <名稱> 指定新的預設金鑰。", "That was the default key. Run gputw-mcp-cli key default <name> to choose a new one.";
    cli_default_is: "預設金鑰：{name}", "Default key: {name}";
    cli_no_default: "尚未設定預設金鑰。", "No default key is set.";
    cli_default_set: "已將「{name}」設為預設金鑰。", "“{name}” is now the default key.";
    cli_default_cleared: "已清除預設金鑰。", "Cleared the default key.";
    cli_check_result: "{name}：{status}", "{name}: {status}";
    probe_unreachable: "無法連線 GPUtw", "Could not reach GPUtw";
    cli_needs_default: "尚未設定預設金鑰，請指定金鑰名稱或 --all。", "No default key is set; give a key name or --all.";
    cli_expiry_set: "金鑰「{name}」的到期日：{date}", "Expiry date for “{name}”: {date}";
    cli_unknown_client: "不支援的用戶端：{client}。請用 codex、claude、agy 或 json。", "Unsupported client: {client}. Use codex, claude, agy or json.";
    cli_launcher_in_temp: or_unix("gputw-mcp.exe 位在暫存資料夾。請先把整個 GPUtw-MCP 資料夾解壓縮到固定位置，再登錄到 AI 工具。", "gputw-mcp 位在暫存資料夾。請先把整個 GPUtw-MCP 資料夾移到固定位置，再登錄到 AI 工具。"), or_unix("gputw-mcp.exe is in a temporary folder. Extract the whole GPUtw-MCP folder to a permanent location before registering it with an AI tool.", "gputw-mcp is in a temporary folder. Move the whole GPUtw-MCP folder to a permanent location before registering it with an AI tool.");
    cli_resolve_named: "--stdio 現在會使用具名金鑰「{name}」（{source}）。", "--stdio would use named key “{name}” ({source}).";
    cli_resolve_unnamed: "--stdio 現在會使用：{source}。", "--stdio would use: {source}.";
    cli_no_legacy_key: or_unix("使用者環境變數中沒有 GPUTW_API_KEY。", "這個指令只在 Windows 上有作用。請改用 gputw-mcp-cli key add <名稱>。"), or_unix("There is no GPUTW_API_KEY user environment variable.", "This command only works on Windows. Use gputw-mcp-cli key add <name> instead.");
    cli_imported: "已把 GPUTW_API_KEY 匯入為具名金鑰「{name}」。", "Imported GPUTW_API_KEY as named key “{name}”.";
    cli_imported_default: "它也成為預設金鑰。", "It is now also the default key.";
    cli_env_removed: "已刪除使用者環境變數 GPUTW_API_KEY。已開啟的程式可能仍保有舊值，重新開啟後生效。", "Deleted the GPUTW_API_KEY user environment variable. Programs that are already open may keep the old value until restarted.";
    manager_title: "GPUtw MCP 管理", "GPUtw MCP Manager";
    manager_window_title: "GPUtw MCP 管理 {version}", "GPUtw MCP Manager {version}";
    app_banner: "有新版本 {latest}，目前使用 {version}。", "Version {latest} is available. You are using {version}.";
    button_app_update: "更新…", "Update…";
    button_app_download: "下載頁…", "Download page…";
    update_title: "更新 GPUtw MCP", "Update GPUtw MCP";
    update_versions_line: "目前版本：{version}\n新版本：{latest}", "Current version: {version}\nNew version: {latest}";
    update_effects: "更新會中斷 AI 工具在本機的 MCP 連線與瀏覽器存取，完成後請重新開啟 AI 工具，並重新啟動瀏覽器存取。雲端 GPU 執行個體與金鑰不受影響。", "Updating stops web access and the local MCP connections of your AI tools. Start them again afterwards. Cloud GPU instances keep running, and your keys are kept.";
    update_looking: "正在查詢新版本…", "Looking for a new version…";
    update_size: "下載大小：{size} MB", "Download size: {size} MB";
    update_progress: "已下載 {done} / {size} MB", "Downloaded {done} of {size} MB";
    update_checking: "正在檢查下載的檔案…", "Checking the downloaded file…";
    update_is_current: "已經是最新版本。", "You already have the latest version.";
    update_failed_network: "無法下載更新（{error}）。請稍後再試，或從下載頁安裝。", "Could not download the update ({error}). Try again later, or install it from the download page.";
    update_failed_check: "更新沒有通過安全檢查，所以沒有安裝（{error}）。請從下載頁安裝。", "The update did not pass the security check and was not installed ({error}). Install it from the download page.";
    update_failed_file: "無法儲存更新（{error}）。", "Could not store the update ({error}).";
    update_failed_start: "無法啟動安裝程式（{error}）。請從下載頁安裝。", "Could not start the installer ({error}). Install it from the download page.";
    button_update_now: "更新", "Update";
    update_done: "已更新到 {version}。\n請重新開啟 AI 工具，才能再次連線。如果有使用瀏覽器存取，也請重新啟動；臨時網址會更換。", "Updated to {version}.\nRestart your AI tools to connect again. If you use web access, start it again too; a temporary URL will change.";
    update_incomplete: "更新到 {latest} 沒有完成，目前仍是 {version}。\n安裝記錄：{log}", "The update to {latest} did not finish. This is still {version}.\nInstallation log: {log}";
    update_running: "GPUtw MCP 正在更新。請等更新完成後再開啟。", "GPUtw MCP is being updated. Open it again when the update has finished.";
    update_manager_busy: "「GPUtw MCP 管理」正在使用中。請先完成或關閉它的對話方塊，再重新選擇更新。", "GPUtw MCP Manager is busy. Finish or close its dialog, then choose the update again.";
    tab_keys: "金鑰", "Keys";
    keys_intro: "金鑰只存放在這台電腦的 Windows 認證管理員。MCP 用戶端用 --key <名稱> 選擇具名金鑰；沒有指定時使用預設金鑰。", "Keys are stored only in Windows Credential Manager on this computer. MCP clients pick a named key with --key <name>, or use the default key.";
    keys_help_link: "<a>如何取得金鑰</a>", "<a>How to get an API key</a>";
    banner_temp: "這個程式位在暫存資料夾。請先把整個 GPUtw-MCP 資料夾解壓縮到固定位置；在那之前無法複製登錄指令。", "This program is running from a temporary folder. Extract the whole GPUtw-MCP folder to a permanent location first; copying registration commands is disabled until then.";
    banner_legacy: "偵測到使用者環境變數 GPUTW_API_KEY。它以明文存放，並會傳給你開啟的每個程式，建議匯入為具名金鑰。", "The GPUTW_API_KEY user environment variable is set. It is stored as plain text and passed to every program you start, so import it as a named key.";
    button_import: "匯入為具名金鑰…", "Import as named key…";
    onboarding: "開始使用：\n1. 新增金鑰：按「新增金鑰…」，貼上在 GPUtw 建立的金鑰。\n2. 連接到 AI 工具：按「連接到 AI 工具…」，把登錄指令貼到 PowerShell 執行。\n3. 在 AI 工具中試用：重新開啟 AI 工具，請它列出你的 GPUtw 執行個體。", "Getting started:\n1. Add a key: click Add key… and paste a key you created on GPUtw.\n2. Connect to an AI tool: click Connect to AI tool… and run the registration command in PowerShell.\n3. Try it: reopen the AI tool and ask it to list your GPUtw instances.";
    column_name: "名稱", "Name";
    column_default: "預設", "Default";
    column_expiry: "到期日", "Expiry date";
    column_status: "狀態", "Status";
    column_tail: "金鑰結尾", "Key ending";
    column_in_use: "使用中", "In use";
    button_add: "新增金鑰…", "Add key…";
    button_rotate: "更換金鑰…", "Replace key…";
    button_rename: "重新命名…", "Rename…";
    button_set_default: "設為預設", "Set as default";
    button_remove: "移除…", "Remove…";
    button_check: "檢查狀態", "Check status";
    button_connect: "連接到 AI 工具…", "Connect to AI tool…";
    connections_label: "使用中的連線", "Active connections";
    column_client: "用戶端", "Client";
    column_key: "金鑰", "Key";
    column_source: "來源", "Source";
    column_started: "開始時間", "Started";
    check_done: "金鑰「{name}」：{status}", "Key “{name}”: {status}";
    add_title: "新增金鑰", "Add key";
    rotate_title: "更換金鑰「{name}」", "Replace key “{name}”";
    field_name: "名稱", "Name";
    field_key: "金鑰", "API key";
    field_expiry: "到期日", "Expiry date";
    expiry_hint: "取消勾選日期表示不會到期。", "Clear the date check box if the key never expires.";
    make_default: "設為預設金鑰", "Use as the default key";
    clear_clipboard: "儲存後清除剪貼簿", "Clear the clipboard after saving";
    rejected_title: "金鑰無效", "Key rejected";
    rejected_question: "GPUtw 拒絕了這支金鑰（HTTP 401）。可能貼錯、已過期或已被撤銷。", "GPUtw rejected this key (HTTP 401). It may be mistyped, expired or revoked.";
    button_back: "返回修改", "Go back";
    button_save_anyway: "仍要儲存", "Save anyway";
    saved_unchecked: "無法連線 GPUtw，金鑰已儲存，狀態為「未檢查」。", "Could not reach GPUtw. The key was saved as not checked.";
    rename_title: "重新命名金鑰", "Rename key";
    rename_label: "「{name}」的新名稱：", "New name for “{name}”:";
    renamed_notice: "已改名。用 --key {old} 登錄的 MCP 用戶端要改成 --key {new}，否則下次連線會被拒絕。", "Renamed. Change MCP clients registered with --key {old} to --key {new}; otherwise their next connection will be refused.";
    remove_title: "移除金鑰", "Remove key";
    remove_question: "要從這台電腦移除金鑰「{name}」嗎？\n只會從這台電腦刪除，GPUtw 上的金鑰仍然有效。", "Remove key “{name}” from this computer?\nThis only deletes it here; the key stays valid on GPUtw.";
    button_remove_confirm: "移除", "Remove";
    choose_default_title: "選擇預設金鑰", "Choose default key";
    choose_default_label: "移除的是預設金鑰。要改用哪支當預設金鑰？", "You removed the default key. Which key should be the default now?";
    no_default_choice: "不設定預設金鑰", "No default key";
    import_title: "匯入 GPUTW_API_KEY", "Import GPUTW_API_KEY";
    import_name_label: "具名金鑰的名稱：", "Name for the named key:";
    import_delete_question: "已匯入為「{name}」。要刪除使用者環境變數 GPUTW_API_KEY 嗎？刪除後它不會再以明文傳給其他程式。", "Imported as “{name}”. Delete the GPUTW_API_KEY user environment variable? It will no longer be passed to other programs as plain text.";
    button_keep: "保留", "Keep";
    button_delete: "刪除", "Delete";
    connect_title: "連接到 AI 工具", "Connect to AI tool";
    connect_key_label: "金鑰", "Key";
    connect_default_key: "預設金鑰（不加 --key）", "Default key (no --key)";
    connect_client_label: "AI 工具", "AI tool";
    connect_command_label: "登錄指令（不含金鑰本身）：", "Registration command (it does not contain the key):";
    button_copy: "複製", "Copy";
    copied: "已複製。", "Copied.";
    connect_claude_hint: "如果先前登錄過，請先執行：claude mcp remove --scope user gputw", "If you registered it before, first run: claude mcp remove --scope user gputw";
    button_close: "關閉", "Close";
    menu_web_access: "瀏覽器存取：開啟中…", "Web access: on…";
    client_web_access: "瀏覽器存取", "Web access";
    tab_web: "瀏覽器 AI", "Browser AI";
    web_intro: "給 claude.ai、ChatGPT 這類在瀏覽器裡使用的 AI 一個 MCP 網址，讓它使用 GPUtw。關閉這個視窗後仍會繼續，直到你按「停止」、登出 Windows 或關閉 GPUtw MCP。", "Gives AI assistants that run in a browser, such as claude.ai or ChatGPT, an MCP URL for GPUtw. It keeps running after this window closes, until you press Stop, sign out of Windows or stop GPUtw MCP.";
    web_mode_label: "網址", "URL";
    web_mode_temporary: "臨時網址：Cloudflare 免費 Tunnel，每次啟動都會變", "Temporary URL: free Cloudflare Tunnel, changes at every start";
    web_mode_fixed: "固定網址：自己的 Cloudflare Tunnel", "Fixed URL: your own Cloudflare Tunnel";
    web_mode_local: "只限這台電腦：不使用 Tunnel", "This computer only: no tunnel";
    web_hint_temporary: "注意：每次啟動都會換一個新網址，舊網址立刻失效，你必須到 AI 工具換成新的。不想每次更換，請改用固定網址。目前 claude.ai 常常連不上臨時網址，建議 Claude 使用固定網址。", "Important: every start creates a new URL and the old one stops working, so you must replace it in your AI tool each time. Use a fixed URL to avoid that. claude.ai currently often fails to connect to temporary URLs; a fixed URL is recommended for Claude.";
    web_hint_fixed: "在 Cloudflare 建立 Tunnel 並新增 public hostname，Service 填 {service}，再把 hostname 與 Tunnel token 填在這裡。", "Create a tunnel in Cloudflare, add a public hostname with the service {service}, then enter the hostname and the tunnel token here.";
    web_hint_local: "網頁版 AI 從它們自己的伺服器連線，連不到這個網址。只適合這台電腦上的程式，或你自己架設的反向代理。", "AI assistants on the web connect from their own servers and cannot reach this URL. It is only for programs on this computer, or your own reverse proxy.";
    web_key_label: "金鑰", "Key";
    web_default_key: "預設金鑰", "Default key";
    web_missing_key: "{name}（已不存在）", "{name} (no longer exists)";
    web_hostname_label: "Hostname", "Hostname";
    web_token_label: "Tunnel token", "Tunnel token";
    web_token_saved: "已儲存在 Windows 認證管理員", "Saved in Windows Credential Manager";
    web_token_none: "尚未設定", "Not set";
    web_token_set: "設定…", "Set…";
    web_token_clear: "清除", "Clear";
    web_token_title: "設定 Tunnel token", "Set tunnel token";
    web_token_prompt: "貼上 Cloudflare 顯示的 token，或整行含有 token 的安裝指令：", "Paste the token that Cloudflare shows, or the whole install command that contains it:";
    web_token_invalid: "這不是 Cloudflare Tunnel token。它以 eyJ 開頭，請完整複製。", "This is not a Cloudflare Tunnel token. It starts with eyJ; copy all of it.";
    web_token_argument: "Tunnel token 不能放在命令列參數。請執行 gputw-mcp-cli web token，再依提示貼上，或加 --stdin 從標準輸入讀取。", "Do not pass a tunnel token as a command-line argument. Run gputw-mcp-cli web token and paste it when asked, or add --stdin to read it from standard input.";
    web_protocol_label: "Protocol", "Protocol";
    web_protocol_auto: "auto：先用 QUIC，不通再用 HTTP/2", "auto: QUIC first, then HTTP/2";
    web_protocol_quic: "quic：UDP 7844", "quic: UDP 7844";
    web_protocol_http2: "http2：TCP 7844，網路封鎖 UDP 時使用", "http2: TCP 7844, for networks that block UDP";
    web_port_label: "本機 port", "Local port";
    web_images_label: "自訂映像", "Custom images";
    web_images_disabled: "不允許（預設）", "Not allowed (default)";
    web_images_create: "只允許用來建立新的執行個體", "Allowed for new instances only";
    web_images_switch: "允許建立，也允許更換現有執行個體的映像", "Allowed for new instances and to replace the image of existing ones";
    web_safety: "網址裡有一段隨機密碼。拿到完整網址的人就能用這支金鑰，包括開啟會計費的 GPU，請把網址當成密碼保管。建議使用權限較小的金鑰。讀取本機檔案的 upload-to-vault 與容器內的 exec-in-instance 不會開放。", "The URL contains a random secret. Anyone with the whole URL can use this key, including starting GPUs that cost money, so treat the URL like a password. A key with few permissions is recommended. The tools upload-to-vault, which reads files on this computer, and exec-in-instance are not offered.";
    button_web_start: "啟動", "Start";
    button_web_stop: "停止", "Stop";
    button_web_copy: "複製網址", "Copy URL";
    button_web_renew: "更換網址密碼…", "Renew URL secret…";
    button_web_log: "開啟記錄檔", "Open log";
    button_web_guide: "設定說明", "How to set up";
    web_status_off: "未啟動。", "Off.";
    web_status_starting: "正在啟動…", "Starting…";
    web_status_checking_temporary: "正在確認網址能不能使用，請先不要貼到 AI 工具。新網址可能需要幾分鐘；如果剛才還能用，請檢查網路。", "Checking whether the URL works; do not give it to an AI tool yet. A new URL can take a few minutes. If it worked before, check the network.";
    web_status_checking_fixed: "網址還沒有通到這裡。請確認 Cloudflare 上這個 hostname 的 Service 是 {service}。", "The URL does not lead here yet. Check that the service of this hostname in Cloudflare is {service}.";
    web_status_ready: "已啟動，網址可以使用。", "On. The URL works.";
    web_status_ready_local: "已啟動，只有這台電腦能使用。", "On, for this computer only.";
    web_temporary_warning: "這是臨時網址，下次啟動就會換掉。請到 AI 工具更新網址；Claude 的連接器不能改網址，要先移除再重新新增。", "This URL is temporary and changes at the next start. Update it in your AI tool; Claude cannot edit the URL of a connector, so remove the connector and add it again.";
    web_temporary_title: "臨時網址每次都會變", "Temporary URLs change every time";
    web_temporary_question: "這次啟動會產生新的網址，之前的臨時網址已經失效。

啟動後請到 AI 工具（例如 Claude 或 ChatGPT 的連接器設定）把網址換成新的，每次啟動都要換一次。停止、重新開機或更新程式後也一樣。

要啟動嗎？", "This start creates a new URL. The previous temporary URL no longer works.

Afterwards, replace the URL in your AI tool, for example in the connector settings of Claude or ChatGPT. You must do this after every start, and also after a stop, a restart of the computer or an update of this app.

Start now?";
    web_renew_title: "更換網址密碼", "Renew URL secret";
    web_renew_question: "要更換網址裡的密碼嗎？目前的網址會立刻失效，使用它的 AI 工具都要換成新網址。", "Replace the secret in the URL? The current URL stops working at once, and every AI tool that uses it needs the new one.";
    button_web_renew_confirm: "更換", "Renew";
    web_copied: "已複製完整網址。請把它當成密碼保管。", "Copied the whole URL. Treat it like a password.";
    web_port_invalid: "本機 port 必須是 1024 到 65535 的數字。", "The local port must be a number from 1024 to 65535.";
    web_hostname_invalid: "請輸入 Tunnel 的 public hostname，例如 mcp.example.com。", "Enter the public hostname of your tunnel, for example mcp.example.com.";
    web_stop_failed: or_unix("無法停止瀏覽器存取。請從通知區域圖示選「關閉 GPUtw MCP」。", "無法停止瀏覽器存取。請稍後再試，或結束 gputw-mcp --web 這個程序。"), or_unix("Could not stop web access. Choose “Stop GPUtw MCP” from the notification-area icon.", "Could not stop web access. Try again, or end the process gputw-mcp --web.");
    web_notice_temporary_title: "臨時網址已更換", "New temporary URL";
    web_notice_temporary_body: or_unix("每次啟動的網址都不同，舊網址已失效。點選這則通知開啟管理視窗，複製新網址後到 AI 工具更新。", "每次啟動的網址都不同，舊網址已失效。請執行 gputw-mcp-cli web url，把新網址更新到 AI 工具。"), or_unix("The URL is different at every start, and the old one no longer works. Click to open the manager, copy the new URL and update it in your AI tool.", "The URL is different at every start, and the old one no longer works. Run gputw-mcp-cli web url and update it in your AI tool.");
    web_notice_ended_title: "瀏覽器存取已停止", "Web access has stopped";
    web_ended_stopped: "瀏覽器存取已停止。", "Web access has stopped.";
    web_ended_failed: "瀏覽器存取無法繼續，原因請看記錄檔。", "Web access could not continue. See the log for the reason.";
    web_ended_already_running: "瀏覽器存取已經在執行。", "Web access is already running.";
    web_ended_port_in_use: "本機 port 已被其他程式使用，請改用另一個 port。使用固定網址時，Cloudflare 上的 Service 也要一起改。", "Another program uses the local port. Choose another one. With a fixed URL, change the service in Cloudflare too.";
    web_port_suggestion: "port {port} 已被其他程式使用。目前可用的是 {free}，請改用它再啟動，並更新使用這個網址的程式。", "Another program uses port {port}. Port {free} is free: choose it and start again, then update the programs that use this URL.";
    web_port_suggestion_fixed: "port {port} 已被其他程式使用。目前可用的是 {free}，請改用它，並把 Cloudflare 上的 Service 改成 http://127.0.0.1:{free} 再啟動。", "Another program uses port {port}. Port {free} is free: choose it, change the service in Cloudflare to http://127.0.0.1:{free}, then start again.";
    web_ended_key: or_unix("找不到或無法讀取要使用的金鑰。請到「金鑰」分頁新增金鑰並設為預設，或在這裡選一支。環境變數 GPUTW_API_KEY 不能用於瀏覽器存取，請先匯入。", "找不到或無法讀取要使用的金鑰。請用 gputw-mcp-cli key add <名稱> --default 新增，或用 gputw-mcp-cli web set --key <名稱> 選一支。環境變數 GPUTW_API_KEY 不能用於瀏覽器存取。"), or_unix("The key to use is missing or cannot be read. Add one on the Keys tab and make it the default, or choose one here. The GPUTW_API_KEY variable cannot be used for web access; import it first.", "The key to use is missing or cannot be read. Add one with gputw-mcp-cli key add <name> --default, or choose one with gputw-mcp-cli web set --key <name>. The GPUTW_API_KEY variable cannot be used for web access.");
    web_ended_no_cloudflared: "找不到 cloudflared，或檔案已被修改。請重新下載。", "cloudflared is missing or was changed. Download it again.";
    web_ended_no_token: "尚未設定 Tunnel token。", "No tunnel token is set.";
    web_ended_no_hostname: "尚未設定 hostname。", "No hostname is set.";
    web_ended_token_rejected: "Cloudflare 不接受這個 Tunnel token。它可能已撤銷，請重新設定。", "Cloudflare refused the tunnel token. It may have been revoked; set it again.";
    web_ended_no_connection: "無法連上 Cloudflare Tunnel。請檢查網路，或把 protocol 改成 http2 再試。詳情請看記錄檔。", "Could not connect to Cloudflare Tunnel. Check the network, or try the protocol http2. The log has details.";
    web_ended_temporary: "臨時 Tunnel 已中斷，網址已失效。重新啟動會產生新網址，AI 工具也要更新。", "The temporary tunnel ended and its URL no longer works. A new start creates a new URL, which you must update in your AI tool.";
    web_ended_server: "GPUtw MCP 伺服器意外停止。請重新啟動；若再次發生，請看記錄檔。", "The GPUtw MCP server stopped unexpectedly. Start again; if it happens again, see the log.";
    web_still_running: "GPUtw 還在處理這個要求。請不要重複送出，改用查詢狀態的工具（例如 get-instance-status 或 list-vault-downloads）確認結果。", "GPUtw is still working on this request. Do not send it again; check the result with a status tool such as get-instance-status or list-vault-downloads.";
    web_custom_image_refused: or_unix("沒有送出任何要求：瀏覽器存取的設定不允許這個工具使用 customImage。請改用 templateId 或 template。如果使用者要允許自訂映像，必須自己在電腦上停止瀏覽器存取，到「GPUtw MCP 管理」的「瀏覽器 AI」分頁更改「自訂映像」，再重新啟動。", "沒有送出任何要求：瀏覽器存取的設定不允許這個工具使用 customImage。請改用 templateId 或 template。如果使用者要允許自訂映像，必須自己在電腦上執行 gputw-mcp-cli web set --custom-images，再重新啟動瀏覽器存取。"), or_unix("Nothing was sent: the settings of web access do not allow customImage for this tool. Use templateId or template instead. To allow custom images, the user must stop web access on their computer, change Custom images on the Browser AI tab of GPUtw MCP Manager, and start it again.", "Nothing was sent: the settings of web access do not allow customImage for this tool. Use templateId or template instead. To allow custom images, the user must run gputw-mcp-cli web set --custom-images on their computer and start web access again.");
    web_registry_auth_refused: "沒有送出任何要求：瀏覽器存取不接受 registryAuth，以免 registry 密碼經過 AI 服務。請不要向使用者索取密碼。私有映像請改用使用者電腦上的 AI 工具部署。", "Nothing was sent: web access does not accept registryAuth, so that registry passwords do not pass through an AI service. Do not ask the user for the password. Private images can be deployed from an AI tool on the user's computer.";
    cloudflared_title: "下載 cloudflared", "Download cloudflared";
    cloudflared_explain: "建立 Tunnel 需要 Cloudflare 的程式 cloudflared {version}（{size} MB）。它會從 github.com/cloudflare/cloudflared 下載，核對 SHA-256 後存放在你的使用者資料夾。

下載即表示你接受 Cloudflare 的授權與服務條款。", "Tunnels need Cloudflare's program cloudflared {version} ({size} MB). It is downloaded from github.com/cloudflare/cloudflared, checked against its SHA-256 and kept in your user folder.

By downloading it you accept Cloudflare's license and terms of service.";
    cloudflared_license: "授權條款", "License";
    button_download: "下載", "Download";
    cloudflared_failed: "無法下載 cloudflared：{error}", "Could not download cloudflared: {error}";
    cli_web_needs_download: "需要先下載 Cloudflare 的 cloudflared。請執行 gputw-mcp-cli web download。", "Cloudflare's cloudflared is needed first. Run gputw-mcp-cli web download.";
    cli_web_downloaded: "cloudflared {version} 已可使用。", "cloudflared {version} is ready.";
    cli_web_slow: "瀏覽器存取仍在啟動。請稍後執行 gputw-mcp-cli web status。", "Web access is still starting. Run gputw-mcp-cli web status later.";
    cli_web_restart: "新設定會在下次啟動瀏覽器存取時生效。", "The new settings take effect the next time web access starts.";
    cli_web_url_hint: "執行 gputw-mcp-cli web url 顯示完整網址。", "Run gputw-mcp-cli web url to show the whole URL.";
    cli_web_no_url: "目前沒有網址。請先執行 gputw-mcp-cli web start。", "There is no URL yet. Run gputw-mcp-cli web start first.";
    cli_web_not_renewed: "新的網址密碼已存好，但無法通知執行中的瀏覽器存取（{error}），舊網址仍可使用。請先執行 gputw-mcp-cli web stop，再重新啟動。", "The new URL secret is saved, but the running web access could not be told ({error}), so the old URL still works. Run gputw-mcp-cli web stop, then start it again.";
    cli_web_renewed: "網址密碼已更換，舊網址已失效。", "The URL secret was replaced. Earlier URLs no longer work.";
    cli_web_token_saved: "已儲存 Tunnel token。", "Saved the tunnel token.";
    cli_web_token_cleared: "已清除 Tunnel token。", "Removed the tunnel token.";
    cli_web_invalid: "{flag} 的值無效：{value}", "Invalid value for {flag}: {value}";
    client_codex: "Codex（PowerShell）", "Codex (PowerShell)";
    client_claude: "Claude Code（PowerShell）", "Claude Code (PowerShell)";
    client_agy: "Antigravity CLI（agy，PowerShell）", "Antigravity CLI (agy, PowerShell)";
    client_json: "JSON 設定", "JSON configuration";
    menu_platform_status: "平台狀態：{state}", "Platform status: {state}";
    platform_operational: "正常運作", "Operational";
    platform_degraded: "效能降低", "Degraded performance";
    platform_affected: "服務受影響", "Service disruption";
    menu_platform_announcements: "平台公告 ({count})", "Platform announcements ({count})";
    notice_platform_worse_title: "GPUtw 平台狀態：{state}", "GPUtw platform status: {state}";
    notice_platform_services: "受影響的服務：{services}", "Affected services: {services}";
    notice_platform_open: "按這則通知開啟狀態頁。", "Click this notification to open the status page.";
    notice_platform_recovered_title: "GPUtw 平台已恢復正常運作", "The GPUtw platform is operational again";
    notice_platform_recovered_body: "所有服務都已恢復正常運作。", "All services are operational again.";
    notice_platform_important_title: "GPUtw 重要公告 ({count})", "GPUtw important announcements ({count})";
    platform_list_separator: "、", ", ";
    skill_link_refused: or_unix("{path} 是符號連結或 junction。Skill 安裝不會經由連結寫入。", "{path} 是符號連結。Skill 安裝不會經由連結寫入。"), or_unix("{path} is a symbolic link or junction. Skill installation never writes through links.", "{path} is a symbolic link. Skill installation never writes through links.");
    skill_not_a_folder: "{path} 不是資料夾，無法在裡面放入 Skill 檔案。請移走或重新命名這個檔案後再試一次。", "{path} is not a folder, so Skill files cannot be placed in it. Move or rename that file, then try again.";
    skill_not_a_file: "{path} 是資料夾，不是檔案，所以 GPUtw MCP 不會更動它。請移走或重新命名這個資料夾後再試一次。", "{path} is a folder, not a file, so GPUtw MCP left it alone. Move or rename that folder, then try again.";
    skill_invalid_path: "{path} 不是有效的 Skill 檔案路徑，所以沒有讀取或寫入。", "{path} is not a valid Skill file path, so nothing was read or written there.";
    skill_folder_missing: "找不到資料夾：{path}", "Folder not found: {path}";
    skill_not_installed: "{path} 沒有由 GPUtw MCP 安裝的 Skill 副本。", "{path} has no Skill copy installed by GPUtw MCP.";
    skill_unmanaged: "{path} 已經存在，但裡面沒有 .gputw-skill.json，不是 GPUtw MCP 安裝的 Skill 副本，所以不會覆蓋。請先移走這個資料夾，或改裝到其他專案。", "{path} already exists without a .gputw-skill.json file, so it is not a Skill copy installed by GPUtw MCP and will not be overwritten. Move the folder away first, or install into another project.";
    skill_marker_invalid: "無法讀取 {path}，或它來自較新版本的 GPUtw MCP，所以這個 Skill 副本維持不變。", "Could not read {path}, or it comes from a newer GPUtw MCP, so this Skill copy was left unchanged.";
    skill_newer_copy: "{path} 的 Skill 副本來自較新的 GPUtw MCP 套件，這個套件的 Skill 比較舊，所以沒有變更。請改用較新的套件；若確定要換回這個版本，執行 gputw-mcp-cli skill update \"{path}\" --downgrade。", "The Skill copy in {path} comes from a newer GPUtw MCP package and this package has an older Skill, so it was left unchanged. Use the newer package, or run gputw-mcp-cli skill update \"{path}\" --downgrade to go back to this version.";
    skill_bundle_damaged: "套件內的 Skill 檔案遺失或已被修改：{path}。請重新解壓縮完整的 GPUtw-MCP 套件。", "A packaged Skill file is missing or modified: {path}. Extract the complete GPUtw-MCP package again.";
    skill_unknown_file: "{path} 不是這個專案中由 GPUtw MCP 管理的 Skill 檔案。請使用 skill status 列出的路徑。", "{path} is not a Skill file that GPUtw MCP manages in this project. Use a path listed by skill status.";
    skill_state_latest: "最新", "Up to date";
    skill_state_update: "可更新", "Update available";
    skill_state_changes: "有本地修改", "Local changes";
    skill_state_pinned: "已釘選", "Pinned";
    skill_state_newer: "比套件新", "Newer than package";
    skill_version_changes: "{version}（{count} 個檔案保留本地修改）", "{version} ({count} files keep local changes)";
    skill_version_change: "{version}（{count} 個檔案保留本地修改）", "{version} ({count} file keeps local changes)";
    skill_bundle_unavailable: or_unix("無法讀取套件內的 Skill：{error}。請確認 skill 資料夾和 gputw-mcp.exe 在同一個資料夾。", "無法讀取套件內的 Skill：{error}。請確認 skill 資料夾和 gputw-mcp 在同一個資料夾。"), or_unix("Could not read the packaged Skill: {error}. Make sure the skill folder is next to gputw-mcp.exe.", "Could not read the packaged Skill: {error}. Make sure the skill folder is next to gputw-mcp.");
    cli_skill_installed: "已把 Skill {version} 安裝到 {dir}（{agents}）。", "Installed Skill {version} in {dir} ({agents}).";
    cli_skill_already: "{dir} 已有 Skill 副本，檔案沒有變更（{agents}）。要更新請執行 gputw-mcp-cli skill update。", "{dir} already has a Skill copy; no files changed ({agents}). Run gputw-mcp-cli skill update to update it.";
    cli_skill_updated: "已把 {path} 更新到 Skill {version}。", "Updated {path} to Skill {version}.";
    cli_skill_kept: "以下檔案有本地修改，已保留（加上 --force <檔案> 或 --force-all 才會覆蓋）：", "These files have local changes and were kept (add --force <file> or --force-all to overwrite them):";
    cli_skill_deleted: "以下檔案已在本機刪除，沒有放回（加上 --force <檔案> 可以放回）：", "These files were deleted locally and were not restored (add --force <file> to restore them):";
    cli_skill_skipped: "略過已釘選的專案：{path}", "Skipped pinned project: {path}";
    cli_skill_skipped_newer: "略過 {path}：它的 Skill 比這個套件新。請改用較新的 GPUtw MCP 套件。", "Skipped {path}: its Skill is newer than this package. Use a newer GPUtw MCP package.";
    cli_skill_failed: "無法更新 {path}：{error}", "Could not update {path}: {error}";
    cli_skill_updated_all: "已更新 {count} 個專案。", "Updated {count} projects.";
    cli_skill_no_projects: "還沒有安裝 Skill 的專案。執行 gputw-mcp-cli skill install <專案資料夾> 安裝。", "No project has the Skill yet. Run gputw-mcp-cli skill install <project-folder> to install it.";
    cli_skill_list_header: "專案資料夾 | 釘選", "Project folder | Pinned";
    cli_skill_status_header: "專案資料夾 | AI 工具 | 版本 | 狀態", "Project folder | AI tools | Version | Status";
    cli_skill_changed_line: "  本地修改：{path}", "  Local change: {path}";
    cli_skill_deleted_line: "  已刪除：{path}", "  Deleted: {path}";
    cli_skill_bundle: "套件內的 Skill：{version}（{commit}）", "Packaged Skill: {version} ({commit})";
    cli_skill_no_changes: "沒有本地修改。", "No local changes.";
    cli_skill_pinned: "已釘選 {path}。skill update --all 會略過它。", "Pinned {path}. skill update --all skips it.";
    cli_skill_unpinned: "已解除釘選 {path}。", "Unpinned {path}.";
    cli_bad_agents: "--agent 只接受 claude、codex、gemini，以逗號分隔。", "--agent accepts claude, codex and gemini, separated by commas.";
    cli_missing_project: "請指定專案資料夾。", "Specify a project folder.";
    cli_update_target: "請指定專案資料夾，或使用 --all。", "Specify a project folder or --all.";
    cli_force_conflict: "--force 與 --force-all 不能同時使用。", "Use either --force or --force-all, not both.";
    cli_force_with_all: "--all 只能搭配 --force-all。", "--all can only be combined with --force-all.";
    cli_downgrade_with_all: "--downgrade 只能用在單一專案，不能搭配 --all。", "--downgrade works on one project at a time, not with --all.";
    tab_skill: "Skill", "Skill";
    skill_intro: "把 GPUtw 官方 Skill 安裝到專案資料夾，讓 Claude Code、Codex 與 Gemini CLI 學會使用 GPUtw。更新時會保留你修改過的檔案。", "Install the official GPUtw Skill in a project folder so that Claude Code, Codex and Gemini CLI learn how to use GPUtw. Updates keep the files you have changed.";
    skill_column_project: "專案資料夾", "Project folder";
    skill_column_agents: "AI 工具", "AI tools";
    skill_column_version: "版本", "Version";
    button_skill_install: "安裝到資料夾…", "Install in folder…";
    button_skill_update: "更新", "Update";
    button_skill_update_all: "全部更新", "Update all";
    button_pin: "釘選", "Pin";
    button_unpin: "解除釘選", "Unpin";
    button_open_folder: "開啟資料夾", "Open folder";
    skill_pick_folder: "選擇要安裝 Skill 的專案資料夾", "Choose the project folder for the Skill";
    skill_pick_folder_failed: "無法取得所選資料夾的路徑。請選擇磁碟或網路共用上的一般資料夾。", "Could not get the path of the chosen folder. Choose a regular folder on a drive or network share.";
    skill_agents_title: "選擇 AI 工具", "Choose AI tools";
    skill_agents_label: "要為哪些 AI 工具安裝 Skill？Codex 與 Gemini CLI 共用 .agents\\skills\\gputw。", "Which AI tools should get the Skill? Codex and Gemini CLI share .agents\\skills\\gputw.";
    skill_agents_none: "請至少選擇一個 AI 工具。", "Choose at least one AI tool.";
    skill_installed_notice: "已把 Skill {version} 安裝到 {path}。", "Installed Skill {version} in {path}.";
    skill_already_notice: "{path} 已有 Skill 副本，檔案沒有變更。要更新請在清單中選取這個專案，再按「更新」。", "{path} already has a Skill copy; no files changed. To update it, select the project in the list and click Update.";
    skill_updated_notice: "已把 {path} 更新到 Skill {version}。", "Updated {path} to Skill {version}.";
    skill_kept_notice: "以下檔案有本地修改，已保留：\n{files}", "These files have local changes and were kept:\n{files}";
    skill_updated_all_notice: "已更新 {count} 個專案，略過 {skipped} 個已釘選的專案。", "Updated {count} projects and skipped {skipped} pinned projects.";
    skill_failed_notice: "無法更新 {path}：{error}", "Could not update {path}: {error}";
    skill_skipped_newer_notice: "略過 {path}：它的 Skill 比這個套件新。請改用較新的 GPUtw MCP 套件。", "Skipped {path}: its Skill is newer than this package. Use a newer GPUtw MCP package.";
}

pub fn for_lang(lang: Lang) -> &'static Text {
    match lang {
        Lang::TraditionalChinese => &ZH,
        Lang::English => &EN,
    }
}

/// Strings for the user's display language.
pub fn t() -> &'static Text {
    for_lang(lang::ui_lang())
}

/// Replaces every `{name}` in `template` with its value.
pub fn fill(template: &str, values: &[(&str, &str)]) -> String {
    let mut text = template.to_owned();
    for (name, value) in values {
        text = text.replace(&format!("{{{name}}}"), value);
    }
    text
}

#[cfg(test)]
fn placeholders(template: &str) -> Vec<&str> {
    let mut names = Vec::new();
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        let after = &rest[start + 1..];
        let Some(end) = after.find('}') else {
            break;
        };
        names.push(&after[..end]);
        rest = &after[end + 1..];
    }
    names.sort_unstable();
    names.dedup();
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_languages_define_every_text_with_the_same_placeholders() {
        let zh = ZH.entries();
        let en = EN.entries();
        assert_eq!(zh.len(), en.len());
        for ((name, chinese), (other, english)) in zh.into_iter().zip(en) {
            assert_eq!(name, other);
            assert!(!chinese.is_empty() && !english.is_empty(), "{name}");
            assert_eq!(placeholders(chinese), placeholders(english), "{name}");
        }
    }

    #[test]
    fn fill_replaces_every_named_value() {
        assert_eq!(
            fill(
                "金鑰「{name}」剩 {days} 天，{name}",
                &[("name", "school"), ("days", "3")]
            ),
            "金鑰「school」剩 3 天，school"
        );
    }

    #[test]
    fn language_selects_the_table() {
        assert_eq!(for_lang(Lang::English).tray_connected, "MCP connected");
        assert_eq!(
            for_lang(Lang::TraditionalChinese).tray_connected,
            "MCP 已連線"
        );
    }
}
