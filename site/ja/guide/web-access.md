# ブラウザー AI（MCP の URL）

claude.ai や ChatGPT のようにブラウザーで使う AI は、手元のコンピューターのプログラムを起動できず、URL が必要です。**Web アクセス**は、GPUtw 公式 MCP サーバーを URL で使えるようにします。

このページでは Windows の GPUtw MCP Manager を使います。Linux と macOS では、同じ機能を[コマンドライン](./linux-macos#web-access)で使えます。

::: warning URL はパスワードと同じように扱ってください
URL にはランダムな秘密の文字列が含まれます。URL 全体を知っている人は、課金される GPU の起動を含め、そのキーでできることをすべて実行できます。権限をできるだけ絞った[名前付きキー](./api-keys)を使い、不要なときは停止してください。
:::

アプリの画面は繁体字中国語と英語に対応しています。以下では英語の表示名を使います。

## URL を選ぶ {#choose-a-url}

| 選択肢 | URL | 用途 |
| --- | --- | --- |
| **Temporary URL** | Cloudflare の無料 Tunnel。アカウント不要。**起動するたびに変わります。** | 試用 |
| **Fixed URL** | 自分の Cloudflare Tunnel。URL は変わりません。 | 継続的な利用、Claude での利用 |
| **This computer only** | `http://127.0.0.1:47820/…`。Tunnel は使いません。 | このコンピューター上のプログラムや、自分のリバースプロキシ。ブラウザー AI のサービスからは接続できません。 |

<figure class="doc-figure">

![GPUtw MCP Manager の Browser AI タブ](/screenshots/en/manager-web.png)

<figcaption>GPUtw MCP Manager の Browser AI タブ</figcaption>
</figure>

## 一時的な URL {#temporary-url}

1. GPUtw MCP Manager の **Browser AI** タブで **Temporary URL** を選びます。
2. キーを選び、**Start** をクリックします。初回は Cloudflare の `cloudflared` をダウンロードするか確認されます。
3. URL が使えるという状態になるまで待ちます。通常は 30 秒以内です。早すぎる段階で AI ツールに URL を渡すと、接続の失敗がしばらく記憶されることがあります。
4. **Copy URL** をクリックし、[AI ツールに追加](#add-the-url)します。

::: danger URL は毎回入れ替える必要があります
起動するたびに新しい URL が作られ、以前の URL は使えなくなります。**Stop** の後、コンピューターの再起動後、アプリの更新後も同じです。そのたびに AI ツール側の URL を更新してください。それを避けたい場合は、固定 URL を使ってください。
:::

2026 年 11 月以降、`trycloudflare.com` の URL を使う Claude のコネクターの多くが接続に失敗しており、Anthropic が[問題を追跡しています](https://github.com/anthropics/claude-ai-mcp/issues/1214)。Claude では固定 URL を使ってください。Cloudflare は無料 Tunnel の稼働時間を保証していません。

## 固定 URL {#fixed-url}

Cloudflare アカウントと、Cloudflare で管理しているドメインが必要です。

1. Cloudflare ダッシュボードで種類が **Cloudflared** の Tunnel を作成し、トークン、またはトークンを含むインストールコマンドをコピーします。そのコマンドを実行する必要はありません。
2. Tunnel に `mcp.example.com` のような public hostname を追加し、Service を `http://127.0.0.1:47820` にします。Manager でローカルポートを変えた場合は、こちらも変更します。
3. Manager で **Fixed URL** を選び、hostname を入力し、**Set…** からトークンを貼り付けます。トークンは Windows の資格情報マネージャーに保存されます。
4. **Start** をクリックし、URL が使えるという状態になったら [AI ツールに追加](#add-the-url)します。

<figure class="doc-figure">

![固定 URL の設定](/screenshots/en/manager-web-fixed.png)

<figcaption>固定 URL の設定</figcaption>
</figure>

Cloudflare 側で AI サービスからの接続を許可しておく必要があります。遮断される場合は、ドメインの **Security > Settings > Bot traffic** を確認してください。この hostname の前に Cloudflare Access のログインを置かないでください。

### Protocol {#protocol}

| Protocol | Cloudflare への接続 |
| --- | --- |
| `auto` | まず QUIC、つながらなければ HTTP/2。既定値です。 |
| `quic` | QUIC のみ（UDP 7844）。 |
| `http2` | HTTP/2 のみ（TCP 7844）。UDP を遮断するネットワークで試してください。 |

### ローカルポート {#local-port}

ポート 47820 が使用中の場合、一時的な URL は空いている別のポートを自動で使います。ほかの選択肢では、ポートが URL や Cloudflare の Service に含まれるため自動では変えず、Manager が空いているポートを提案します。

## AI ツールに URL を追加する {#add-the-url}

メニューやプランの制限は変わることがあるため、実際の画面と異なる場合があります。

- **Claude**：[コネクター](https://claude.ai/customize/connectors)を開き、**Add custom connector** を選んで URL を貼り付け、**No sign-in** を選びます。コネクターの URL は編集できません。URL が変わったら、コネクターを削除して追加し直してください。
- **ChatGPT**：[Plugins](https://chatgpt.com/plugins) を開き、カスタム MCP サーバーを追加して URL を貼り付け、**No authentication** を選びます。利用できるかどうかは、プランとワークスペースによります。
- **その他のサービス**：Streamable HTTP と認証なしを選びます。

その後、AI に `list-gpus` を呼び出すよう頼んでください。

## URL で使える機能 {#what-the-url-offers}

2 つを除くすべての公式ツールを使えます。使えないのは、このコンピューター上の自分のファイルをどれでも読み取れる `upload-to-vault` と、コンテナー内の root シェルである `exec-in-instance` です。今後の GPUtw リリースで追加されるツールも、確認が済むまでは表示されません。

Web アクセスは名前付きキーだけを使い、ユーザー環境変数 `GPUTW_API_KEY` は使いません。既定のキーがない場合は、公開カタログだけを使えます。

50 秒を超える処理は「実行中」と報告されます。AI サービスが待つのをやめてしまうためです。処理は GPUtw 側で続くので、AI に状態を確認させてください。

### カスタムイメージ {#custom-images}

`customImage` を使うと、AI はあなたの GPUtw アカウントで任意のコンテナーイメージを任意のコマンドで実行できます。Web アクセスは、**Custom images** または `gputw-mcp-cli web set --custom-images` で許可しない限り、これを拒否します。

| 選択肢 | コマンドライン | AI ができること |
| --- | --- | --- |
| **Not allowed**（既定） | `disabled` | カスタムイメージは使えません。 |
| **Allowed for new instances only** | `create-only` | カスタムイメージからインスタンスを作成できます。 |
| **Allowed for new instances and to replace the image of existing ones** | `create-and-switch` | さらに、既存のインスタンスのイメージを入れ替えられます。`/vault` 以外の内容はすべて消えます。 |

選択は保存され、次回の起動から、URL を知っているすべての人に適用されます。不要になったら **Not allowed** に戻してください。0.6.1 までは、カスタムイメージからのインスタンス作成が常に許可されていました。更新後は、ここで許可する必要があります。

プライベートレジストリのパスワード（`registryAuth`）は、AI サービスを経由してしまうため、常に拒否されます。プライベートイメージは、このコンピューター上の AI ツールからデプロイしてください。そちらはこの設定の影響を受けません。

この設定の対象は `customImage` だけです。GPUtw のテンプレートはイメージ名でも指定でき、GPUtw がそこで自社のテンプレートだけを受け付けるかどうかは確認できていません。権限の少ないキーの代わりにはなりません。

## 停止と、漏れた URL の交換 {#stop-or-replace}

Manager のウィンドウを閉じても Web アクセスは動き続けます。**Stop**、[通知領域](./notification-area)の **Stop GPUtw MCP**、Windows からのサインアウト、アプリの更新で終了します。自動では起動しません。

URL を他人に知られた可能性がある場合は、**Renew URL secret…** をクリックしてください。以前の URL はすぐに使えなくなります。

## うまくいかないとき {#troubleshooting}

| 問題 | 対処 |
| --- | --- |
| URL がまだここにつながらない | 固定 URL の場合、Cloudflare の Service が Manager に表示されたものと同じか確認します。 |
| Cloudflare Tunnel に接続できない | protocol を `http2` にするか、別のネットワークを試します。 |
| Cloudflare がトークンを拒否した | トークンをコピーし直します。Cloudflare でトークンを更新すると、古いものは使えません。 |
| ローカルポートが使用中 | メッセージで提案されたポートを選びます。固定 URL の場合は Cloudflare の Service も変更します。 |

**Open log** で、Web アクセスと cloudflared のメッセージを確認できます。URL の秘密の文字列は取り除かれています。[コマンドライン](../reference/cli#web-access)でも同じ操作ができます。
