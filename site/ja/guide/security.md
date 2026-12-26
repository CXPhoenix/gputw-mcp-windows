# セキュリティ上の注意

- `GPUtw-MCP` フォルダーは、自分だけが書き込める場所に置いてください。このフォルダーを変更できる人は、ランチャーや同梱の Node.js を差し替えられます。インストーラーの既定のフォルダーは、自分の Windows ユーザープロファイル内にあります。
- ランチャーは公式 MCP を起動する前に `NODE_OPTIONS`、`NODE_PATH`、`NODE_COMPILE_CACHE`、`NODE_TLS_REJECT_UNAUTHORIZED` を取り除きます。独自の証明機関を使うネットワークでは `NODE_EXTRA_CA_CERTS` を使ってください。
- Windows では、`gputw-mcp.exe` と `gputw-mcp-cli.exe` は、実行時に読み込む DLL を System32 からのみ探します。どのシステムでも、ランチャーとコマンドラインツールは API キーを含むコマンドライン引数は受け付けず、画面にはキーの末尾 4 文字だけを表示します。
- Skill の導入では、選んだプロジェクト内の `.claude\skills\gputw\`、`.claude\commands\gputw-*.md`、`.agents\skills\gputw\` にだけ書き込みます。シンボリックリンクとジャンクションは拒否し、パッケージ内の各 Skill ファイルを `upstream.json` で固定した SHA-256 と照合します。
- [Web アクセス](./web-access)は 127.0.0.1 だけで待ち受け、URL の秘密の文字列が正しくなければ何も返しません。`upload-to-vault` と `exec-in-instance` は提供せず、許可しない限り[カスタムイメージ](./web-access#custom-images)を拒否し、名前付きキーだけを使い、URL の秘密の文字列と Tunnel のトークンは Windows の資格情報マネージャー、または Linux や macOS のキーの保存先に保存します。cloudflared は起動のたびに `cloudflared.json` で固定した SHA-256 と照合します。Windows では、実行中のファイルをロックして変更も防ぎます。Linux と macOS ではロックできないため、自分だけが書き込めるフォルダーに置きます。

## キーの保存場所 {#where-keys-are-kept}

名前付きキーは、ファイルではなく、使用中の Windows アカウントの資格情報マネージャーに保存されます。macOS ではログインキーチェーン、Linux では Secret Service に保存されます。どちらも使えない場合でも、ランチャーがキーを自動的にファイルへ書き込むことはありません（[キーの保存先がないサーバーとコンテナー](./linux-macos#without-a-key-store)を参照）。登録コマンドに入るのはキーの名前だけで、キーそのものは決して入りません。

Windows のユーザー環境変数 `GPUTW_API_KEY` はキーを平文でレジストリに保存し、起動するすべてのプログラムに渡します。代わりに名前付きキーとして取り込んでください（[API キー](./api-keys#the-gputw-api-key-user-variable)を参照）。

## 問題の報告 {#reporting-a-problem}

ログを共有する前に、API キーやアカウント固有の情報を削除してください。不具合の報告に記載する内容は[ビルドとテスト](../reference/build-and-test#contributing)を参照してください。
