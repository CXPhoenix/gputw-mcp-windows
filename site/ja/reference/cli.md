# コマンドライン

パッケージには 2 つのプログラムがあります。

- `gputw-mcp.exe` は、クライアントに MCP を提供し、GPUtw MCP Manager を開きます。
- `gputw-mcp-cli.exe` は、キーと Skill を扱うコンソールツールです。

どちらもプログラムのフォルダーから実行してください。インストーラーを使った場合は `%LOCALAPPDATA%\Programs\GPUtw-MCP`、ZIP の場合は展開した `GPUtw-MCP` フォルダーです。[Linux と macOS](#linux-and-macos) でも、いくつかの違いを除いて同じコマンドを使えます。

## gputw-mcp.exe {#gputw-mcp-exe}

```text
gputw-mcp.exe --stdio [--key <name>] | --keys | --version | --check-updates
```

| 使い方 | 動作 |
| --- | --- |
| `--stdio` | stdio で MCP を提供します。MCP クライアントのコマンドにはこれを指定します。 |
| `--stdio --key <name>` | 上と同じですが、名前付きキー `<name>` を使います。そのキーが見つからない場合、接続は開始しません。 |
| 引数なし、または `--keys` | GPUtw MCP Manager を開きます。 |
| `--version` | バージョンを表示します。 |
| `--check-updates` | このアプリの新しいバージョンの有無と、GitHub と npm の公式バージョンを確認し、JSON で出力します。 |

API キーそのものを引数として渡さないでください。どちらのプログラムも受け付けません。

## gputw-mcp-cli.exe {#gputw-mcp-cli-exe}

引数なしで `.\gputw-mcp-cli.exe` を実行するとすべてのコマンドが表示されます。`--json` を付けるとプログラムで読み取りやすい形式で出力します。

```text
gputw-mcp-cli [--json] <command>

  key list [--check]
  key add <name> [--expires <yyyy-mm-dd>|never] [--default] [--stdin] [--no-check]
  key rotate <name> [--expires <yyyy-mm-dd>|never] [--default] [--stdin] [--no-check]
  key rename <old-name> <new-name>
  key remove <name> [--yes]
  key default [<name>|--clear]
  key check [<name>|--all]
  key expires <name> <yyyy-mm-dd>|never
  key command [<name>] [--client codex|claude|agy|json]
  key resolve [--key <name>]
  key import-env [--name <name>] [--remove-env] [--no-check]
  skill install <project-folder> [--agent claude,codex,gemini]
  skill update <project-folder> [--force <file>]… [--force-all] [--downgrade]
  skill update --all [--force-all]
  skill status [<project-folder>]
  skill diff <project-folder> [<file>]
  skill pin <project-folder>
  skill unpin <project-folder>
  skill list
  connections
  web status|start|stop|url|renew|download
  web set [--mode temporary|fixed|local] [--key <name>|--default-key]
          [--hostname <hostname>] [--protocol auto|quic|http2] [--port <port>]
           [--custom-images disabled|create-only|create-and-switch]
  web token [--stdin|--clear]
  --version
```

### キー {#keys}

| コマンド | 動作 |
| --- | --- |
| `key list [--check]` | 名前付きキーを一覧表示します。名前、既定かどうか、有効期限、状態、キーの末尾、接続で使用中かどうかを表示します。 |
| `key add <name>` | 新しい名前付きキーを保存します。入力したキーを画面に表示せずに受け付けます。`--stdin` を付けると標準入力から読み取ります。`--no-check` を付けない限り、キーは GPUtw で確認されます。拒否されたキーは保存されません。 |
| `key rotate <name>` | 既存の名前のキーを置き換えます。有効期限と確認履歴はリセットされます。 |
| `key rename <old-name> <new-name>` | キーの名前を変更します。`--key <old-name>` で登録した MCP クライアントは変更してください。 |
| `key remove <name> [--yes]` | このコンピューターからキーを削除します。GPUtw 上では有効なままです。対話型のコンソールがない場合は `--yes` が必要です。 |
| `key default [<name>\|--clear]` | 既定のキーを表示、設定、または解除します。 |
| `key check [<name>\|--all]` | キーを GPUtw で確認します。 |
| `key expires <name> <yyyy-mm-dd>\|never` | キーの有効期限を設定または解除します。 |
| `key command [<name>] [--client codex\|claude\|agy\|json]` | Codex（既定）、Claude Code、Antigravity CLI（`agy`）用の登録コマンド、または JSON 形式の設定を出力します。入るのはキーの名前だけで、キーそのものは決して入りません。 |
| `key resolve [--key <name>]` | `--stdio` がどのキーを使うか、またそのキーの取得元を表示します。 |
| `key import-env` | ユーザー環境変数 `GPUTW_API_KEY` を名前付きキーとして取り込みます。`--remove-env` を付けると、取り込み後に変数を削除します。 |

キーの名前には英小文字、数字、アンダースコア、ハイフンを使います。先頭は英字または数字で、長さは 32 文字までです。

### Skill {#skill}

| コマンド | 動作 |
| --- | --- |
| `skill install <project-folder>` | パッケージ内の Skill を導入します。`--agent` で `claude`、`codex`、`gemini` から選びます。既定では 3 つすべてです。 |
| `skill update <project-folder>` | 1 つのプロジェクトを更新します。`--force <file>` または `--force-all` を付けない限り、ローカルの変更は残ります。`--downgrade` を付けると、*Newer than package* のコピーをこのパッケージの Skill に戻します。 |
| `skill update --all` | 固定されていないすべてのプロジェクトを更新します。`--all` と組み合わせられるのは `--force-all` だけです。 |
| `skill status [<project-folder>]` | プロジェクトのフォルダー、AI ツール、バージョン、状態を表示します。 |
| `skill diff <project-folder> [<file>]` | パッケージ内の版に対するローカルの変更を表示します。 |
| `skill pin` / `skill unpin` | プロジェクトを `skill update --all` の対象外にするか、対象に戻します。 |
| `skill list` | Skill を導入したプロジェクトを一覧表示します。 |

### 接続 {#connections}

`connections` は、現在の Windows セッションで有効な接続を一覧表示します。プロセス ID、クライアント、キー、キーの取得元、接続の開始時刻を表示します。

### Web アクセス {#web-access}

| コマンド | 動作 |
| --- | --- |
| `web status` | Web アクセスが動作中かどうかと設定を表示します。URL の秘密の文字列は隠します。 |
| `web set …` | 設定を変更します。`--mode` は `temporary`、`fixed`、`local`、`--protocol` は `auto`、`quic`、`http2`、`--custom-images` は `disabled`、`create-only`、`create-and-switch` です（[カスタムイメージ](../guide/web-access#custom-images)を参照）。次回の起動から有効です。 |
| `web token [--stdin\|--clear]` | 自分の Cloudflare Tunnel のトークンを保存または削除します。トークンを引数にすることはできません。 |
| `web download` | cloudflared をダウンロードします。実行すると、Cloudflare のライセンスと利用規約に同意したことになります。 |
| `web start` / `web stop` | Web アクセスを起動して URL が使えるまで待つか、停止します。**`temporary` モードでは起動のたびに URL が変わります。** |
| `web url` | URL 全体を表示します。パスワードと同じように扱ってください。 |
| `web renew` | URL の秘密の文字列を交換します。以前の URL はすぐに使えなくなります。 |

設定手順は[ブラウザー AI](../guide/web-access)を参照してください。

## Linux と macOS {#linux-and-macos}

プログラムの名前は `gputw-mcp` と `gputw-mcp-cli` で、`.exe` は付きません。`gputw-mcp-cli` は `gputw-mcp` へのリンクなので、`gputw-mcp key …` も使えます。異なる点は次のとおりです。

- GPUtw MCP Manager はありません。`gputw-mcp` には引数が必要で、`--keys` は使えません。
- `key import-env` は使えません。
- `key command` は、PowerShell ではなく POSIX シェル用のコマンドを出力します。
- `key add`、`key rotate`、`web token` には、ターミナルまたは `--stdin` が必要です。Windows では、コンソールがない場合にウィンドウを開きます。
- `connections` は、自分のアカウントの接続を一覧表示します。

インストール方法とそのほかの説明は [Linux と macOS](../guide/linux-macos) を参照してください。
