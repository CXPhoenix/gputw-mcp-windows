# 構成

```text
MCP client ── stdio ── Rust launcher ── stdio ── Official GPUtw MCP
                            └── Windows tray and update notifications
```

MCP クライアントは `gputw-mcp.exe --stdio` を起動します。Rust 製のランチャーは、その接続で使う API キーを決定し、同梱の Node.js ランタイムで GPUtw 公式 MCP サーバーを起動して、両者の間で MCP メッセージを stdio で受け渡します。同じランチャーが、その Windows セッション内のすべてのクライアントのために通知領域のアイコンを保持します。

[Linux と macOS](../guide/linux-macos) のランチャーは同じプログラムですが、通知領域のアイコン、GPUtw MCP Manager、アプリ内からの更新はありません。Windows で通知として表示されるキーに関するメッセージは、標準エラー出力に書き込まれます。理由は [ADR 0008](https://github.com/CXPhoenix/gputw-mcp-windows/blob/main/docs/adr/0008-linux-and-macos-without-a-gui.md) にあります。

[ブラウザー AI](../guide/web-access) では、`gputw-mcp.exe --web` が MCP クライアントの代わりになります。

```text
Browser AI ── HTTPS ── Cloudflare ── cloudflared ── HTTP ── Rust launcher ── stdio ── Official GPUtw MCP
```

すべての HTTP クライアントが 1 つの公式サーバーを共有します。設計の理由は [ADR 0007](https://github.com/CXPhoenix/gputw-mcp-windows/blob/main/docs/adr/0007-web-access-over-secret-url.md) にあります。

## このリポジトリが管理する範囲 {#what-this-repository-maintains}

このリポジトリでは、ランチャーと、Windows、Linux、macOS 向けのパッケージの作成を管理しています。MCP ツールと API の動作は、GPUtw が公式リポジトリで管理しています。

[`upstream.json`](https://github.com/CXPhoenix/gputw-mcp-windows/blob/main/upstream.json) には、同梱する内容を特定するための公式の GitHub リリースタグ、npm 上の MCP バージョン、ソースコミット、整合性の検証に使う値を固定しています。Skill リポジトリのリリースは GitHub、MCP サーバーは npm で公開されるため、バージョン番号は別々に更新されることがあります。

MCP ツールそのものについては [GPUtw MCP のドキュメント](https://gputw.ai/zh-TW/docs/ai-assistant)を参照してください。

## パッケージ {#the-package}

ビルドすると、`gputw-mcp.exe` と `gputw-mcp-cli.exe` を含む `dist/GPUtw-MCP` と、`dist/GPUtw-MCP-windows-x64.zip` が生成されます。インストーラー `GPUtw-MCP-windows-x64-setup.exe` の内容は ZIP と同じです。Linux と macOS のパッケージは `GPUtw-MCP-<platform>.tar.gz` で、プラットフォーム名は `linux-x64`、`linux-arm64`、`macos-x64`、`macos-arm64` です。これらには `gputw-mcp` とリンク `gputw-mcp-cli` が含まれます。どのパッケージにも次のものも含まれます。

- GPUtw 公式 MCP サーバーと、その実行に使う Node.js ランタイム
- `skill\`: `upstream.json` で固定した Skill ファイル
- `licenses\`: GPUtw MCP、Node.js、同梱の依存関係に関するライセンスと著作権表記
