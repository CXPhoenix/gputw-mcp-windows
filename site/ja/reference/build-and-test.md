# ビルドとテスト

Windows 用のパッケージには、Windows x64、Rust MSVC ツールチェーン、Windows SDK、PowerShell 7、Windows の `tar.exe` を使用します。初回ビルドには、バージョンを固定した公式配布物へのアクセスが必要です。

```powershell
.\package-windows.ps1
cargo test --locked --manifest-path tray/Cargo.toml
python -m unittest discover -s tests -v
```

ビルドすると、`gputw-mcp.exe` と `gputw-mcp-cli.exe` を含む `dist/GPUtw-MCP` と、`dist/GPUtw-MCP-windows-x64.zip` が生成されます。

## Linux と macOS {#linux-and-macos}

これらのパッケージは Linux または macOS でビルドします。PowerShell 7.4 以降、Rust、`tar` が必要です。Linux ではさらに `musl-gcc`（Debian と Ubuntu では `musl-tools` パッケージ）、macOS では Xcode command line tools が必要です。Rust のターゲットを最初に一度だけ追加します。たとえば `x86_64-unknown-linux-musl` の場合は次のとおりです。

```sh
rustup target add x86_64-unknown-linux-musl
pwsh ./package-unix.ps1
```

`-Platform` を付けない限り、スクリプトは使用中のコンピューターのプラットフォーム用にビルドし、`dist/GPUtw-MCP-<platform>.tar.gz` を出力します。ほかのターゲットは `aarch64-unknown-linux-musl`、`x86_64-apple-darwin`、`aarch64-apple-darwin` です。

## インストーラー {#installer}

インストーラーのビルドには [Inno Setup 6](https://jrsoftware.org/isinfo.php) が必要です。`winget install --id JRSoftware.InnoSetup -e` でインストールできます。先にパッケージをビルドしてください。`package-installer.ps1` が完成した ZIP をもとに `dist/GPUtw-MCP-windows-x64-setup.exe` を作成します。

```powershell
.\package-installer.ps1
python -m unittest discover -s tests -p test_installer.py -v
```

インストーラーのテストは、独立したテストグループ用のインストーラーを別にビルドします。それを使って、使用中の Windows アカウントで、MCP 接続がある場合とない場合のインストール、更新、アンインストールを確認します。`test_in_app_update.py` は、テスト用のランチャーもビルドし、アプリ内から更新します。

## デスクトップ統合テスト {#desktop-integration-test}

デスクトップ統合テストには Python 3.10 以降と、エクスプローラーが起動している対話型の Windows セッションが必要です。MCP の初期化、通知領域へのアイコン登録、複数クライアントの一括終了、再接続に加えて、独立したテストグループでの名前付きキーを確認します。一時プロジェクトへの Skill の導入、変更、更新も確認します。

## このドキュメント {#this-documentation}

このサイトは `site/` にあり、VitePress でビルドします。ビルドすると、すべての言語について、各ページとドキュメント全体の Markdown ファイルと PDF ファイルも出力します。

```powershell
cd site
npm ci
npx playwright install chromium
npm run build
```

`site/scripts/capture-screenshots.py` は、独立したテストグループのデモデータを使って、アプリの英語版と繁体字中国語版のスクリーンショットを撮影します。

## コントリビュート {#contributing}

不具合を報告する際は、ランチャーのバージョン、配布物に含まれる `upstream.json`、オペレーティングシステムとそのバージョン、使用している MCP クライアント、再現手順を記載してください。ログを共有する前に、API キーやアカウント固有の情報を削除してください。stdio や通知領域アイコンを変更した場合は、提出前にデスクトップ統合テストを実行してください。

## ライセンスとクレジット {#license-and-attribution}

配布物の `licenses/` フォルダーには、GPUtw MCP、Node.js、同梱の依存関係に関するライセンスと著作権表記を収録しています。独自に管理しているランチャー自体は [MIT ライセンス](https://github.com/CXPhoenix/gputw-mcp-windows/blob/main/LICENSE)で公開しています。
