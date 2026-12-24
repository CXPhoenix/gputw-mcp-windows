# Linux と macOS

GPUtw MCP は Linux と macOS でも動作しますが、グラフィカルな画面はありません。ターミナルで `gputw-mcp-cli` を使って管理します。このプロジェクトは Windows 向けに始まったため、ほかのページは主に Windows 版を説明しています。このページでは異なる点を説明します。

| 機能 | Windows | Linux と macOS |
| --- | --- | --- |
| Codex、Claude Code などの MCP クライアントのローカル接続 | あり | あり |
| [名前付きキー](./api-keys)、既定のキー、有効期限 | あり | あり |
| プロジェクトへの [GPUtw Skill](./skill) の導入 | あり | あり |
| ブラウザー AI 向けの [Web アクセス](./web-access) | あり | あり |
| GPUtw MCP Manager と[通知領域のアイコン](./notification-area) | あり | なし |
| プラットフォームの稼働状況とお知らせ | あり | なし |
| インストーラーとアプリ内からの更新 | あり | なし |
| キーに関する警告 | 通知 | [MCP クライアントのログ](#messages) |

## 動作条件 {#requirements}

| コンピューター | `uname -sm` の出力 | パッケージ |
| --- | --- | --- |
| Linux、x64 | `Linux x86_64` | `GPUtw-MCP-linux-x64.tar.gz` |
| Linux、arm64 | `Linux aarch64` | `GPUtw-MCP-linux-arm64.tar.gz` |
| Intel プロセッサ搭載の Mac | `Darwin x86_64` | `GPUtw-MCP-macos-x64.tar.gz` |
| Apple シリコン搭載の Mac | `Darwin arm64` | `GPUtw-MCP-macos-arm64.tar.gz` |

- **Linux** では glibc 2.28 以降が必要です。たとえば Debian 10、Ubuntu 20.04、RHEL 8 が該当します。使用中のバージョンは `ldd --version` で確認できます。Alpine Linux のように glibc を使わないディストリビューションでは動作しません。
- **macOS** は 11 以降が必要です。Cloudflare 経由で Web アクセスを使う場合は、`cloudflared` の条件により 13 以降が必要です。

どちらの条件も、GPUtw MCP が使うプログラムによるものです。Node.js 22 はパッケージに含まれているため、自分でインストールする必要はありません。

## インストール {#install}

macOS でも、ターミナルでダウンロードしてください。[ブラウザーでダウンロードすると macOS にブロックされます](#gatekeeper)。`platform` には `linux-x64`、`linux-arm64`、`macos-x64`、`macos-arm64` のいずれかを設定します。

```sh
platform=linux-x64
mkdir -p ~/.local/opt
cd ~/.local/opt
curl -fLO "https://github.com/CXPhoenix/gputw-mcp-windows/releases/latest/download/GPUtw-MCP-$platform.tar.gz"
```

### ダウンロードしたファイルを確認する {#check-the-download}

ファイルの SHA-256 を[リリースノート](https://github.com/CXPhoenix/gputw-mcp-windows/releases/latest)の値と比べ、一致した場合だけ先に進んでください。

Linux：

```sh
sha256sum "GPUtw-MCP-$platform.tar.gz"
```

macOS：

```sh
shasum -a 256 "GPUtw-MCP-$platform.tar.gz"
```

### 展開する {#extract}

```sh
tar -xzf "GPUtw-MCP-$platform.tar.gz"
rm "GPUtw-MCP-$platform.tar.gz"
~/.local/opt/GPUtw-MCP/gputw-mcp --version
```

`GPUtw-MCP` フォルダーはまとめたまま扱ってください。恒久的な場所で、自分だけが書き込める場所であれば、別の場所に置いてもかまいません。

### ~/.local/bin にリンクを作る {#links}

この手順は省略できます。リンクを作ると、どのフォルダーからでも `gputw-mcp-cli` を実行できます。

```sh
mkdir -p ~/.local/bin
ln -sf ~/.local/opt/GPUtw-MCP/gputw-mcp ~/.local/opt/GPUtw-MCP/gputw-mcp-cli ~/.local/bin/
```

`~/.local/bin` が `PATH` に含まれている必要があります。macOS では通常含まれていないため、`~/.zshrc` に `export PATH="$HOME/.local/bin:$PATH"` を追加し、新しいターミナルを開いてください。

このページのコマンドでは `gputw-mcp-cli` と書きます。リンクを作らない場合は、`~/.local/opt/GPUtw-MCP/gputw-mcp-cli` に読み替えてください。

### macOS がプログラムをブロックする場合 {#gatekeeper}

パッケージは Apple の公証を受けていません。ブラウザーはダウンロードしたファイルに印を付け、Gatekeeper は、印が付いていて公証を受けていないプログラムを開くことを拒否します。`curl` はこの印を付けません。

ブラウザーを使った場合は、ファイルとフォルダーを削除し、上の手順のとおり `curl` でダウンロードし直してください。それができない場合は、先に SHA-256 を確認してから、展開したフォルダーの印を取り除きます。

```sh
xattr -dr com.apple.quarantine ~/.local/opt/GPUtw-MCP
```

## キーを追加する {#add-a-key}

公開カタログはキーなしで取得できます。アカウント向けのツールを使うには、GPUtw で作成したキーを[名前付きキー](./api-keys)として保存します。

```sh
gputw-mcp-cli key add school --default
```

キーはターミナルで入力します。入力した内容は画面に表示されません。キーを引数として渡すことはできません。パスワードマネージャーなど、ほかのプログラムから読み取る場合は、`key add school --stdin` にパイプで渡してください。

Linux と macOS には Windows のようなユーザー環境変数がないため、`key import-env` は使えません。シェルで export した `GPUTW_API_KEY` は、MCP クライアントを通じてランチャーに渡ることがあります。その場合は既定のキーより優先されるため、名前付きキーを使うならシェルの設定から削除してください。`--key` は常に最優先です。

## AI ツールに登録する {#register-with-your-ai-tool}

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

これらの接続は既定のキーを使います。別のキーを使うには、末尾に `--key <name>` を付けるか、ランチャーでコマンド全体を出力します。

```sh
gputw-mcp-cli key command school --client claude
```

`--client` には `codex`、`claude`、`agy`、`json` を指定できます。Claude Code に `gputw` がすでに登録されている場合は、先に `claude mcp remove --scope user gputw` を実行してください。

AI ツールを再起動し、`list-gpus` で公開 GPU カタログを取得するよう依頼します。

## Skill を導入する {#install-the-skill}

```sh
gputw-mcp-cli skill install ~/work/my-project
gputw-mcp-cli skill status
gputw-mcp-cli skill update --all
```

導入される内容と、更新しても変更が残るしくみについては、[GPUtw Skill](./skill) を参照してください。

## Web アクセス {#web-access}

URL の種類と、AI ツールへの追加方法は[ブラウザー AI](./web-access) で説明しています。一時的な URL を使う場合は、次のコマンドを実行します。

```sh
gputw-mcp-cli web download
gputw-mcp-cli web set --mode temporary --key school
gputw-mcp-cli web start
gputw-mcp-cli web url
```

`web download` は Cloudflare の `cloudflared` をダウンロードします。実行すると、Cloudflare のライセンスと利用規約に同意したことになります。ダウンロードは GPUtw MCP のバージョンごとに 1 回だけ必要です。`web start` は URL が使えるようになるまで待ち、`web url` は URL を表示します。ターミナルを閉じても、停止するまで Web アクセスは動き続けます。**一時的な URL は起動するたびに変わります。**

固定 URL を使う場合は、[固定 URL](./web-access#fixed-url) の説明に従って Cloudflare で Tunnel を設定してから、次のコマンドを実行します。

```sh
gputw-mcp-cli web token
gputw-mcp-cli web set --mode fixed --hostname mcp.example.com --key school
gputw-mcp-cli web start
```

`web token` では Tunnel のトークンを入力します。入力した内容は画面に表示されません。

| コマンド | 動作 |
| --- | --- |
| `gputw-mcp-cli web status` | Web アクセスが動作中かどうかと設定を表示します。 |
| `gputw-mcp-cli web stop` | Web アクセスを停止します。 |
| `gputw-mcp-cli web renew` | URL を他人に知られた可能性がある場合に、URL の秘密の文字列を交換します。 |

::: warning URL はパスワードと同じように扱ってください
URL 全体を知っている人は、その URL で使うキーを利用できます。不要なときは Web アクセスを停止してください。
:::

## キーとデータの保存場所 {#where-keys-and-data-are}

| | Linux | macOS |
| --- | --- | --- |
| 名前付きキー、URL の秘密の文字列、Tunnel のトークン | Secret Service（GNOME Keyring、KWallet、KeePassXC など） | ログインキーチェーン |
| データフォルダー | `~/.local/share/gputw-mcp` | `~/Library/Application Support/GPUtw-MCP` |

データフォルダーには、キーの名前と日付、Web アクセスの設定とログ（`web-access.log`）、Skill を導入したプロジェクトの一覧、ダウンロードした `cloudflared` が入ります。開けるのは自分のアカウントだけで、キーそのものは含まれません。

### macOS が許可を求める場合 {#keychain-permission}

キーチェーンにあるキーの使用を `gputw-mcp` に許可するか、macOS が確認することがあります。名前が `gputw-mcp` であることを確かめ、macOS のパスワードを入力して **「常に許可」** を選んでください。**「許可」** を選ぶと、次回も確認されます。

更新するとプログラムが変わるため、macOS はキーごとにもう一度確認します。確認の画面が回答を待っている間に AI ツールが接続をあきらめることがあるため、先にターミナルで回答を済ませてください。

```sh
gputw-mcp-cli key check --all
gputw-mcp-cli web status
```

2 つ目のコマンドは、Web アクセスを使う場合だけ必要です。

## キーの保存先がないサーバーとコンテナー {#without-a-key-store}

サーバー、コンテナー、WSL には、通常 Secret Service がありません。GPUtw MCP がキーを自動的にファイルへ書き込むことはありません。この場合、キーと Web アクセスのコマンドはコード `vault-unavailable` で失敗します。コードは `--json` を付けると表示されます。

代わりに、MCP クライアントの設定で、このサーバーに `GPUTW_API_KEY` を設定してください。多くのクライアントは次のような JSON を読み取ります。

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

Codex は `~/.codex/config.toml` を使います。

```toml
[mcp_servers.gputw]
command = "/home/me/.local/opt/GPUtw-MCP/gputw-mcp"
args = ["--stdio"]
env = { GPUTW_API_KEY = "gputw_live_…" }
```

パスは、自分のフォルダーの絶対パスに置き換えてください。

::: warning 設定ファイルのキーは平文です
このファイルを読めるプログラムは、すべてキーも読み取れます。権限をできるだけ絞ったキーを使い、ファイルを自分だけが読めるようにして（`chmod 600`）、決してコミットしないでください。
:::

| キーの保存先がない場合 | |
| --- | --- |
| 使える機能 | `GPUTW_API_KEY` を設定した `--stdio`、またはキーなしでの公開カタログの取得。Skill。`--check-updates` |
| 使えない機能 | 名前付きキー、既定のキー、`--key <name>`、Web アクセス |

Linux のデスクトップ環境で同じコードが表示された場合は、Secret Service が動作していないか、ロックされたままです。GNOME Keyring、KWallet、KeePassXC のいずれかを起動またはインストールし、Secret Service 統合の設定があれば有効にして、ロックを解除してください。Mac の場合は、ログインキーチェーンがロックされているか、許可が得られなかったか、SSH 接続時のように macOS が確認の画面を表示できないことを意味します。

## メッセージ {#messages}

Linux と macOS では通知は表示されません。キーが拒否された場合、有効期限を過ぎた場合、有効期限が近い場合や、`--key` で指定したキーが見つからないなどの理由で接続を拒否した場合、ランチャーは標準エラー出力に 1 行のメッセージを書き込みます。MCP クライアントは通常、これをこのサーバーのログに残します。既定のキーを読み取れない場合、接続はキーなしで開始され、その旨が 1 行出力されます。

接続が開始しない場合や、アカウント向けのツールが使えない場合は、そのログを見るか、ターミナルで確認してください。

```sh
gputw-mcp-cli key resolve
gputw-mcp-cli key list --check
```

メッセージは繁体字中国語または英語で表示されます。言語は `LC_ALL`、`LC_MESSAGES`、`LANG` の順に決まり、どれにも言語の指定がない場合、macOS ではシステムの優先言語に従います。

## 更新 {#update}

Linux と macOS では、GPUtw MCP は自動で更新されません。新しいバージョンがあるかどうかは、次のコマンドで確認します。

```sh
~/.local/opt/GPUtw-MCP/gputw-mcp --check-updates
```

出力の `app` がこのアプリです。更新の手順は次のとおりです。

1. AI ツールを閉じ、`gputw-mcp-cli web stop` を実行します。
2. [インストール](#install)の説明に従って新しいパッケージをダウンロードし、確認します。まだ展開しないでください。
3. `platform` を設定したターミナルで、フォルダー全体を置き換えます。古いフォルダーに上書きで展開しないでください。

   ```sh
   cd ~/.local/opt
   rm -rf GPUtw-MCP
   tar -xzf "GPUtw-MCP-$platform.tar.gz"
   rm "GPUtw-MCP-$platform.tar.gz"
   ```

4. macOS では、[キーについての確認に回答](#keychain-permission)します。
5. Tunnel を使う場合は `gputw-mcp-cli web download` を実行します。新しいバージョンでは別の `cloudflared` が必要になることがあります。
6. AI ツールを開き直し、`gputw-mcp-cli skill update --all` でプロジェクトの Skill を更新します。

パスは変わらないため、AI ツールの登録はそのまま使えます。キーと設定はこのフォルダーにはないので、そのまま残ります。

## アンインストール {#remove}

1. Web アクセスを停止し、Tunnel のトークンとキーを削除します。`key list` に表示される名前ごとに `key remove` を実行してください。

   ```sh
   gputw-mcp-cli web stop
   gputw-mcp-cli web token --clear
   gputw-mcp-cli key list
   gputw-mcp-cli key remove school
   ```

2. `codex mcp remove gputw`、`claude mcp remove --scope user gputw`、`agy mcp remove gputw` のうち該当するコマンドで、AI ツールから登録を削除します。
3. プログラム、リンク、データフォルダーを削除します。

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

プロジェクト内の Skill のコピーは残ります。Web アクセスを使ったことがある場合は、URL の秘密の文字列もキーの保存先に残りますが、プログラムがなければ何にもアクセスできません。削除したキーは、GPUtw で失効させるまで GPUtw 上では有効なままです。
