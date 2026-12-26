# 브라우저 AI(MCP URL)

claude.ai나 ChatGPT처럼 브라우저에서 쓰는 AI는 내 컴퓨터의 프로그램을 시작할 수 없어서 URL이 필요합니다. **웹 액세스**는 GPUtw 공식 MCP 서버를 URL로 쓸 수 있게 합니다.

이 페이지는 Windows의 GPUtw MCP Manager를 사용합니다. Linux와 macOS에서는 같은 기능을 [명령줄](./linux-macos#web-access)에서 쓸 수 있습니다.

::: warning URL을 비밀번호처럼 다루세요
URL에는 무작위 비밀 문자열이 들어 있습니다. 전체 URL을 가진 사람은 요금이 발생하는 GPU 시작을 포함해 해당 키로 할 수 있는 모든 일을 할 수 있습니다. 권한을 최소한으로 줄인 [이름 있는 키](./api-keys)를 쓰고, 필요 없을 때는 중지하세요.
:::

앱 화면은 번체 중국어와 영어를 지원합니다. 아래에서는 영어 이름을 씁니다.

## URL 선택 {#choose-a-url}

| 선택 | URL | 용도 |
| --- | --- | --- |
| **Temporary URL** | Cloudflare 무료 Tunnel. 계정이 필요 없습니다. **시작할 때마다 바뀝니다.** | 시험해 보기 |
| **Fixed URL** | 내 Cloudflare Tunnel. URL이 바뀌지 않습니다. | 계속 사용, Claude에서 사용 |
| **This computer only** | `http://127.0.0.1:47820/…`. Tunnel을 쓰지 않습니다. | 이 컴퓨터의 프로그램이나 직접 운영하는 리버스 프록시. 브라우저 AI 서비스는 접속할 수 없습니다. |

<figure class="doc-figure">

![GPUtw MCP Manager의 Browser AI 탭](/screenshots/en/manager-web.png)

<figcaption>GPUtw MCP Manager의 Browser AI 탭</figcaption>
</figure>

## 임시 URL {#temporary-url}

1. GPUtw MCP Manager의 **Browser AI** 탭에서 **Temporary URL**을 선택합니다.
2. 키를 고르고 **Start**를 클릭합니다. 처음에는 Cloudflare의 `cloudflared`를 다운로드할지 묻습니다.
3. URL이 작동한다는 상태가 될 때까지 기다립니다. 보통 30초 안에 끝납니다. 너무 일찍 AI 도구에 URL을 주면 접속 실패가 한동안 기억될 수 있습니다.
4. **Copy URL**을 클릭하고 [AI 도구에 추가](#add-the-url)합니다.

::: danger URL을 매번 바꿔야 합니다
시작할 때마다 새 URL이 만들어지고 이전 URL은 작동하지 않습니다. **Stop** 후, 컴퓨터를 다시 시작한 후, 앱을 업데이트한 후에도 마찬가지입니다. 그때마다 AI 도구의 URL을 바꾸세요. 이를 피하려면 고정 URL을 사용하세요.
:::

2026년 11월부터 `trycloudflare.com` URL을 쓰는 많은 Claude 커넥터가 연결에 실패하고 있으며, Anthropic이 [문제를 추적하고 있습니다](https://github.com/anthropics/claude-ai-mcp/issues/1214). Claude에는 고정 URL을 사용하세요. Cloudflare는 무료 Tunnel의 가동 시간을 보장하지 않습니다.

## 고정 URL {#fixed-url}

Cloudflare 계정과 Cloudflare에서 관리하는 도메인이 필요합니다.

1. Cloudflare 대시보드에서 유형이 **Cloudflared**인 Tunnel을 만들고 토큰 또는 토큰이 들어 있는 설치 명령을 복사합니다. 그 명령을 실행할 필요는 없습니다.
2. Tunnel에 `mcp.example.com` 같은 public hostname을 추가하고 Service를 `http://127.0.0.1:47820`으로 설정합니다. Manager에서 로컬 포트를 바꾸면 여기도 바꾸세요.
3. Manager에서 **Fixed URL**을 선택하고 hostname을 입력한 다음 **Set…** 버튼을 클릭해 토큰을 붙여 넣습니다. 토큰은 Windows 자격 증명 관리자에 저장됩니다.
4. **Start**를 클릭하고 URL이 작동한다는 상태가 되면 [AI 도구에 추가](#add-the-url)합니다.

<figure class="doc-figure">

![고정 URL 설정](/screenshots/en/manager-web-fixed.png)

<figcaption>고정 URL 설정</figcaption>
</figure>

Cloudflare가 AI 서비스의 접속을 허용해야 합니다. 차단된다면 도메인의 **Security > Settings > Bot traffic**을 확인하세요. 이 hostname 앞에 Cloudflare Access 로그인을 두지 마세요.

### Protocol {#protocol}

| Protocol | Cloudflare 연결 방식 |
| --- | --- |
| `auto` | 먼저 QUIC, 안 되면 HTTP/2. 기본값입니다. |
| `quic` | QUIC만 사용(UDP 7844). |
| `http2` | HTTP/2만 사용(TCP 7844). UDP를 차단하는 네트워크에서 시도해 보세요. |

### 로컬 포트 {#local-port}

포트 47820이 사용 중이면 임시 URL은 비어 있는 다른 포트를 자동으로 씁니다. 다른 선택에서는 포트가 URL이나 Cloudflare의 Service에 들어 있으므로 자동으로 바꾸지 않고, Manager가 비어 있는 포트를 제안합니다.

## AI 도구에 URL 추가 {#add-the-url}

메뉴와 요금제 제한은 바뀔 수 있으므로 실제 화면이 다를 수 있습니다.

- **Claude**: [커넥터](https://claude.ai/customize/connectors)를 열고 **Add custom connector**를 선택한 뒤 URL을 붙여 넣고 **No sign-in**을 선택합니다. 커넥터의 URL은 수정할 수 없습니다. URL이 바뀌면 커넥터를 제거하고 다시 추가하세요.
- **ChatGPT**: [Plugins](https://chatgpt.com/plugins)를 열고 사용자 지정 MCP 서버를 추가한 뒤 URL을 붙여 넣고 **No authentication**을 선택합니다. 사용 가능 여부는 요금제와 워크스페이스에 따라 다릅니다.
- **기타 서비스**: Streamable HTTP와 인증 없음을 선택합니다.

그런 다음 AI에게 `list-gpus`를 호출해 달라고 요청하세요.

## URL로 쓸 수 있는 기능 {#what-the-url-offers}

두 가지를 제외한 모든 공식 도구를 쓸 수 있습니다. 제외되는 것은 이 컴퓨터에 있는 내 파일을 무엇이든 읽을 수 있는 `upload-to-vault`와 컨테이너 안의 root 셸인 `exec-in-instance`입니다. 이후 GPUtw 릴리스에 추가되는 도구도 확인을 마칠 때까지 표시되지 않습니다.

웹 액세스는 이름 있는 키만 사용하며 사용자 환경 변수 `GPUTW_API_KEY`는 사용하지 않습니다. 기본 키가 없으면 공개 카탈로그만 쓸 수 있습니다.

50초가 넘는 요청은 아직 실행 중이라고 알립니다. AI 서비스가 더 기다리지 않기 때문입니다. 작업은 GPUtw에서 계속되므로 AI에게 상태를 확인하게 하세요.

### 사용자 지정 이미지 {#custom-images}

`customImage`를 쓰면 AI가 내 GPUtw 계정에서 어떤 컨테이너 이미지든 어떤 명령으로든 실행할 수 있습니다. 웹 액세스는 **Custom images** 또는 `gputw-mcp-cli web set --custom-images`로 허용하지 않는 한 이를 거부합니다.

| 선택 | 명령줄 | AI가 할 수 있는 일 |
| --- | --- | --- |
| **Not allowed**(기본값) | `disabled` | 사용자 지정 이미지를 쓸 수 없습니다. |
| **Allowed for new instances only** | `create-only` | 사용자 지정 이미지로 인스턴스를 만들 수 있습니다. |
| **Allowed for new instances and to replace the image of existing ones** | `create-and-switch` | 기존 인스턴스의 이미지도 바꿀 수 있습니다. `/vault` 밖의 내용은 모두 지워집니다. |

선택은 저장되며 다음 시작부터 URL을 가진 모든 사람에게 적용됩니다. 더 이상 필요 없으면 **Not allowed**로 되돌리세요. 0.6.1까지는 사용자 지정 이미지로 인스턴스를 만드는 것이 항상 허용되었습니다. 업데이트한 뒤에는 여기에서 허용해야 합니다.

비공개 레지스트리의 비밀번호(`registryAuth`)는 AI 서비스를 거치게 되므로 항상 거부합니다. 비공개 이미지는 이 컴퓨터의 AI 도구로 배포하세요. 그쪽은 이 설정의 영향을 받지 않습니다.

이 설정은 `customImage`에만 적용됩니다. GPUtw 템플릿은 이미지 이름으로도 지정할 수 있으며, GPUtw가 여기에서 자체 템플릿만 받는지는 확인되지 않았습니다. 권한이 적은 키를 대신할 수는 없습니다.

## 중지하거나 유출된 URL 바꾸기 {#stop-or-replace}

Manager 창을 닫아도 웹 액세스는 계속 실행됩니다. **Stop**, [알림 영역](./notification-area)의 **Stop GPUtw MCP**, Windows 로그아웃, 앱 업데이트로 끝납니다. 저절로 시작되지는 않습니다.

다른 사람이 URL을 알게 되었을 수 있다면 **Renew URL secret…** 버튼을 클릭하세요. 이전 URL은 모두 즉시 작동을 멈춥니다.

## 작동하지 않을 때 {#troubleshooting}

| 문제 | 해결 방법 |
| --- | --- |
| URL이 아직 여기로 연결되지 않음 | 고정 URL이라면 Cloudflare의 Service가 Manager에 표시된 것과 같은지 확인합니다. |
| Cloudflare Tunnel에 연결할 수 없음 | protocol을 `http2`로 바꾸거나 다른 네트워크를 사용해 봅니다. |
| Cloudflare가 토큰을 거부함 | 토큰을 다시 복사합니다. Cloudflare에서 토큰을 교체하면 이전 토큰은 쓸 수 없습니다. |
| 다른 프로그램이 로컬 포트를 사용 중 | 메시지가 제안하는 포트를 선택합니다. 고정 URL이라면 Cloudflare의 Service도 바꿉니다. |

**Open log**에서 웹 액세스와 cloudflared의 메시지를 볼 수 있으며, URL의 비밀 문자열은 제거되어 있습니다. [명령줄](../reference/cli#web-access)에서도 같은 기능을 쓸 수 있습니다.
