# 公式の更新

MCP の接続中、ランチャーは Windows ユーザーごとに 1 日 1 回を上限として、安定版リリースの有無をバックグラウンドで確認します。GitHub のリリース、npm の MCP パッケージ、または[このアプリ](../guide/notification-area#upstream-updates)に新しいバージョンがあると通知を表示します。新しい配布ファイルをビルドして導入するまでは、同梱済みのサーバーを引き続き使用します。

この 3 つをすぐに確認するには、プログラムのフォルダーで次のコマンドを実行します。

```powershell
& .\gputw-mcp.exe --check-updates | ConvertFrom-Json
```

出力の `app` はこのアプリ、`github` は GPUtw 公式プロジェクト、`npm` は公式 MCP パッケージです。

通知領域のメニューにも **Check for updates** と **Upstream release notes** があります。

## 同梱するリリースを更新する {#update-the-bundled-release}

1. [GitHub の公式リリースノート](https://github.com/GPUtw-ai/GPUtw-Skill/releases)を読み、同梱する正確なタグと npm バージョンを選びます。ソースをチェックアウトしたフォルダーで、その組み合わせをプレビューします。以下は現在固定している `v1.4.2` と `1.4.2` の例です。

   ```powershell
   .\update-upstream.ps1 -RepoTag v1.4.2 -McpVersion 1.4.2
   ```

2. 出力に表示されたプレビューフォルダーで、生成された `candidate-upstream.json` と `bundle-imports.txt` を開きます。ソースコミット、単体で実行できるバンドルのインポート先、組み込まれている依存関係のライセンス表記を確認してから適用します。

   ```powershell
   .\update-upstream.ps1 -ReviewedManifest 'path\to\candidate-upstream.json'
   .\package-windows.ps1 -VerifyUpstream
   ```

3. パッケージを再ビルドしてデスクトップ統合テストを実行し、バージョン固定情報と必要な互換性対応をコミットします。導入済みのパッケージを置き換える前に、起動中の MCP セッションを終了してください。
