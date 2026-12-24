# クイックスタート

GPUtw MCP for Windows は、GPUtw 公式 MCP サーバーのためのポータブルランチャーです。MCP クライアントが接続すると、Rust 製のランチャーがサーバーを起動し、通知領域にアイコンを 1 つ表示します。このアイコンで状態の確認、サーバーの停止、更新の確認ができます。配布ファイルには公式サーバーと、その実行に使う Node.js ランタイムが含まれているため、ほかにインストールするものはありません。

このページは Windows 版の説明です。ほかのシステムについては [Linux と macOS](./linux-macos) を参照してください。

## インストール {#install}

1. GitHub の最新リリースから `GPUtw-MCP-windows-x64-setup.exe` をダウンロードします。このサイト上部の **ダウンロード** メニューにリンクがあります。
2. インストーラーを実行します。使用中の Windows アカウント専用に `%LOCALAPPDATA%\Programs\GPUtw-MCP` へインストールされ、管理者権限は不要です。スタートメニューに **GPUtw MCP Manager** が追加されます。
3. 最後のページで **GPUtw MCP Manager を開いて…** にチェックを入れたまま完了します。管理ウィンドウが、キーの追加と AI ツールへの接続を案内します。

::: tip 「Windows によって PC が保護されました」と表示されたら
インストーラーにはコード署名がないため、SmartScreen が警告を表示することがあります。SHA-256 をリリースノートの値と比べ、一致していれば **詳細情報**、**実行** の順に選びます。

```powershell
Get-FileHash .\GPUtw-MCP-windows-x64-setup.exe
```
:::

### ポータブル版 ZIP {#portable-zip}

インストールせずに使う場合は、代わりに `GPUtw-MCP-windows-x64.zip` をダウンロードします。展開し、`GPUtw-MCP` フォルダーをまとめたまま扱ってください。自分だけが書き込める場所に置きます（[セキュリティ上の注意](./security)を参照）。

::: warning 一時フォルダーから実行しない
ZIP から直接、または一時フォルダーからランチャーを実行すると、GPUtw MCP Manager に警告が表示され、登録コマンドをコピーできません。先にフォルダー全体を恒久的な場所に展開してください。
:::

### 更新 {#update}

新しいバージョンが公開されると GPUtw MCP が通知します。通知をクリックするか、通知領域のメニューの **Update to …**、または GPUtw MCP Manager の **Update…** を選びます。確認すると、GPUtw MCP がインストーラーをダウンロードし、署名を検証して実行します。完了すると GPUtw MCP Manager が再び開きます。

ポータブル版 ZIP を使っている場合や、使用中のバージョンに **Update…** ボタンがない場合などは、新しいバージョンのインストーラーを自分でダウンロードして実行することもできます。

インストーラーは同じフォルダーのプログラムを置き換えるため、AI ツールへの登録はそのまま使え、キーも残ります。GPUtw MCP が使用中の場合は、確認してからローカルの接続を停止します。完了後に AI ツールを再起動してください。クラウドの GPU インスタンスは動作し続けます。

これまでポータブル版 ZIP を使っていた場合は、パスが変わるため、インストールしたランチャーを AI ツールに登録し直してください。

### アンインストール {#uninstall}

Windows の **設定** > **アプリ** > **インストールされているアプリ** で **GPUtw MCP for Windows** をアンインストールします。次のものは残ります。

- 名前付きキーと、プロジェクトに導入した Skill。キーも削除する場合は、先に GPUtw MCP Manager で削除してください。
- AI ツールへの登録。`codex mcp remove gputw`、`claude mcp remove --scope user gputw`、`agy mcp remove gputw` のいずれかで削除します。
- `%LOCALAPPDATA%\GPUtw-MCP` にあるランチャーのデータ（キーの名前と日付、Skill を導入したプロジェクトの一覧、状態のキャッシュ）。キーを削除した後は、このフォルダーを削除してもかまいません。

## AI ツールに登録する {#register-with-your-ai-tool}

登録コマンドは GPUtw MCP Manager の **Connect to AI tool…** に表示されます。手動で登録する場合は、PowerShell を開いてプログラムのフォルダーに移動します。ポータブル版 ZIP の場合は、展開したフォルダーに移動してください。

```powershell
cd "$env:LOCALAPPDATA\Programs\GPUtw-MCP"
```

次に、使用する AI ツールにランチャーを登録します。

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

登録を確認するには、`codex mcp get gputw`、`claude mcp get gputw`、`agy mcp list` のいずれかを実行します。

Claude Code は既存の登録を上書きしません。パスやキーを変更するときは、先に `claude mcp remove --scope user gputw` を実行してから登録し直してください。`--scope user` を付けると、すべてのフォルダーでこのサーバーを使えます。

AI ツールを再起動し、`list-gpus` で公開 GPU カタログを取得するよう依頼します。

stdio に対応するほかの MCP クライアントでは、コマンドに `gputw-mcp.exe` の絶対パス、引数に `--stdio` を指定します。

## GPUtw MCP Manager を開く {#open-gputw-mcp-manager}

スタートメニューから **GPUtw MCP Manager** を開くか、`gputw-mcp.exe` をダブルクリックします。**Keys**（キー）タブには API キーと、それを使用中の接続が表示されます。**Skill** タブでは GPUtw Skill をプロジェクトに導入します。**Browser AI** タブではブラウザーの AI 用に URL を用意します。

::: info 注記
アプリの画面は英語で表示されます。
:::

<figure class="doc-figure">

![GPUtw MCP Manager の Keys タブ](/screenshots/en/manager-keys.png)

<figcaption>GPUtw MCP Manager の Keys タブ</figcaption>
</figure>

管理ウィンドウが最初の手順を案内します。

1. **キーを追加する**: **Add key…** をクリックし、GPUtw で作成したキーを貼り付けます。
2. **AI ツールに接続する**: **Connect to AI tool…** をクリックし、表示された登録コマンドを PowerShell で実行します。
3. **試してみる**: AI ツールを開き直し、GPUtw のインスタンスを一覧表示するよう依頼します。

公開カタログはキーなしで取得できます。アカウント向けのツールにはキーが必要です。[API キー](./api-keys)を参照してください。

## 次のステップ {#next-steps}

- [API キー](./api-keys): 名前付きキー、既定のキー、接続がどのキーを使うか。
- [GPUtw Skill](./skill): AI アシスタントに GPUtw の使い方を教えます。
- [ブラウザー AI](./web-access): claude.ai や ChatGPT などで使う URL。
- [通知領域](./notification-area): アイコンとメニューに表示される内容。
