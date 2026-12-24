# Linux와 macOS

GPUtw MCP는 Linux와 macOS에서도 실행되지만 그래픽 화면은 없습니다. 터미널에서 `gputw-mcp-cli`로 관리합니다. 이 프로젝트는 Windows용으로 시작했기 때문에 다른 페이지는 Windows 버전을 중심으로 설명합니다. 이 페이지에서는 다른 점을 설명합니다.

| 기능 | Windows | Linux와 macOS |
| --- | --- | --- |
| Codex, Claude Code 등 MCP 클라이언트의 로컬 연결 | 있음 | 있음 |
| [이름 있는 키](./api-keys), 기본 키, 만료일 | 있음 | 있음 |
| 프로젝트에 [GPUtw Skill](./skill) 설치 | 있음 | 있음 |
| 브라우저 AI를 위한 [웹 액세스](./web-access) | 있음 | 있음 |
| GPUtw MCP Manager와 [알림 영역 아이콘](./notification-area) | 있음 | 없음 |
| 플랫폼 상태와 공지 | 있음 | 없음 |
| 설치 프로그램과 앱 안에서의 업데이트 | 있음 | 없음 |
| 키에 관한 경고 | 알림 | [MCP 클라이언트의 로그](#messages) |

## 요구 사항 {#requirements}

| 컴퓨터 | `uname -sm` 출력 | 패키지 |
| --- | --- | --- |
| Linux, x64 | `Linux x86_64` | `GPUtw-MCP-linux-x64.tar.gz` |
| Linux, arm64 | `Linux aarch64` | `GPUtw-MCP-linux-arm64.tar.gz` |
| Intel 프로세서 Mac | `Darwin x86_64` | `GPUtw-MCP-macos-x64.tar.gz` |
| Apple Silicon Mac | `Darwin arm64` | `GPUtw-MCP-macos-arm64.tar.gz` |

- **Linux**에는 glibc 2.28 이상이 필요합니다. 예를 들면 Debian 10, Ubuntu 20.04, RHEL 8입니다. 사용 중인 버전은 `ldd --version`으로 확인할 수 있습니다. Alpine Linux처럼 glibc를 쓰지 않는 배포판에서는 작동하지 않습니다.
- **macOS**는 11 이상이 필요합니다. Cloudflare를 통해 웹 액세스를 쓰려면 `cloudflared`의 요구 사항 때문에 13 이상이 필요합니다.

두 조건 모두 GPUtw MCP가 사용하는 프로그램에서 비롯됩니다. Node.js 22는 패키지에 들어 있으므로 직접 설치할 필요가 없습니다.

## 설치 {#install}

macOS에서도 터미널에서 다운로드하세요. [브라우저로 다운로드하면 macOS가 차단합니다](#gatekeeper). `platform`을 `linux-x64`, `linux-arm64`, `macos-x64`, `macos-arm64` 중 하나로 설정합니다.

```sh
platform=linux-x64
mkdir -p ~/.local/opt
cd ~/.local/opt
curl -fLO "https://github.com/CXPhoenix/gputw-mcp-windows/releases/latest/download/GPUtw-MCP-$platform.tar.gz"
```

### 다운로드한 파일 확인 {#check-the-download}

파일의 SHA-256을 [릴리스 노트](https://github.com/CXPhoenix/gputw-mcp-windows/releases/latest)의 값과 비교하고, 일치할 때만 계속하세요.

Linux:

```sh
sha256sum "GPUtw-MCP-$platform.tar.gz"
```

macOS:

```sh
shasum -a 256 "GPUtw-MCP-$platform.tar.gz"
```

### 압축 풀기 {#extract}

```sh
tar -xzf "GPUtw-MCP-$platform.tar.gz"
rm "GPUtw-MCP-$platform.tar.gz"
~/.local/opt/GPUtw-MCP/gputw-mcp --version
```

`GPUtw-MCP` 폴더 전체를 함께 유지하세요. 영구적이고 본인만 쓸 수 있는 위치라면 다른 곳에 두어도 됩니다.

### ~/.local/bin에 링크 만들기 {#links}

이 단계는 생략할 수 있습니다. 링크를 만들면 어느 폴더에서든 `gputw-mcp-cli`를 실행할 수 있습니다.

```sh
mkdir -p ~/.local/bin
ln -sf ~/.local/opt/GPUtw-MCP/gputw-mcp ~/.local/opt/GPUtw-MCP/gputw-mcp-cli ~/.local/bin/
```

`~/.local/bin`이 `PATH`에 있어야 합니다. macOS에서는 보통 들어 있지 않으므로 `~/.zshrc`에 `export PATH="$HOME/.local/bin:$PATH"`를 추가하고 새 터미널을 여세요.

이 페이지의 명령은 `gputw-mcp-cli`로 적습니다. 링크를 만들지 않았다면 대신 `~/.local/opt/GPUtw-MCP/gputw-mcp-cli`를 쓰세요.

### macOS가 프로그램을 차단하는 경우 {#gatekeeper}

패키지는 Apple의 공증을 받지 않았습니다. 브라우저는 다운로드한 파일에 표시를 남기고, Gatekeeper는 표시가 있으면서 공증되지 않은 프로그램을 열지 않습니다. `curl`은 이 표시를 남기지 않습니다.

브라우저를 사용했다면 파일과 폴더를 삭제하고 위의 방법대로 `curl`로 다시 다운로드하세요. 그럴 수 없다면 먼저 SHA-256을 확인한 다음, 압축을 푼 폴더에서 표시를 제거합니다.

```sh
xattr -dr com.apple.quarantine ~/.local/opt/GPUtw-MCP
```

## 키 추가 {#add-a-key}

공개 카탈로그 조회는 키 없이 작동합니다. 계정 관련 도구를 사용하려면 GPUtw에서 만든 키를 [이름 있는 키](./api-keys)로 저장하세요.

```sh
gputw-mcp-cli key add school --default
```

이 명령은 터미널에서 키를 묻고, 입력 내용을 화면에 표시하지 않습니다. 키는 인수로 전달할 수 없습니다. 비밀번호 관리자 같은 다른 프로그램에서 읽으려면 `key add school --stdin`에 파이프로 전달하세요.

Linux와 macOS에는 Windows와 같은 사용자 환경 변수가 없으므로 `key import-env`를 사용할 수 없습니다. 셸에서 export한 `GPUTW_API_KEY`는 MCP 클라이언트를 거쳐 런처에 전달될 수 있습니다. 그러면 기본 키보다 우선하므로, 이름 있는 키를 사용한다면 셸 설정에서 제거하세요. `--key`는 항상 가장 우선합니다.

## AI 도구에 등록 {#register-with-your-ai-tool}

Codex:

```sh
codex mcp add gputw -- "$HOME/.local/opt/GPUtw-MCP/gputw-mcp" --stdio
```

Claude Code:

```sh
claude mcp add --scope user gputw -- "$HOME/.local/opt/GPUtw-MCP/gputw-mcp" --stdio
```

Antigravity CLI(`agy`):

```sh
agy mcp add gputw -- "$HOME/.local/opt/GPUtw-MCP/gputw-mcp" --stdio
```

이 연결들은 기본 키를 사용합니다. 다른 키를 사용하려면 끝에 `--key <name>`을 붙이거나, 런처로 전체 명령을 출력하세요.

```sh
gputw-mcp-cli key command school --client claude
```

`--client`에는 `codex`, `claude`, `agy`, `json`을 지정할 수 있습니다. Claude Code에 `gputw`가 이미 등록되어 있으면 먼저 `claude mcp remove --scope user gputw`를 실행하세요.

AI 도구를 다시 시작한 뒤 `list-gpus`로 공개 GPU 카탈로그를 조회해 달라고 요청합니다.

## Skill 설치 {#install-the-skill}

```sh
gputw-mcp-cli skill install ~/work/my-project
gputw-mcp-cli skill status
gputw-mcp-cli skill update --all
```

무엇이 설치되는지, 업데이트할 때 변경 사항이 어떻게 유지되는지는 [GPUtw Skill](./skill)을 참고하세요.

## 웹 액세스 {#web-access}

URL의 종류와 AI 도구에 URL을 추가하는 방법은 [브라우저 AI](./web-access)에서 설명합니다. 임시 URL을 쓰려면 다음을 실행합니다.

```sh
gputw-mcp-cli web download
gputw-mcp-cli web set --mode temporary --key school
gputw-mcp-cli web start
gputw-mcp-cli web url
```

`web download`는 Cloudflare의 `cloudflared`를 다운로드하며, 실행하면 Cloudflare의 라이선스와 서비스 약관에 동의하는 것입니다. GPUtw MCP 버전마다 한 번만 다운로드하면 됩니다. `web start`는 URL이 작동할 때까지 기다리고, `web url`은 URL을 표시합니다. 터미널을 닫아도 중지할 때까지 웹 액세스는 계속 실행됩니다. **임시 URL은 시작할 때마다 바뀝니다.**

고정 URL을 쓰려면 [고정 URL](./web-access#fixed-url)의 설명대로 Cloudflare에서 Tunnel을 설정한 다음 실행합니다.

```sh
gputw-mcp-cli web token
gputw-mcp-cli web set --mode fixed --hostname mcp.example.com --key school
gputw-mcp-cli web start
```

`web token`은 입력 내용을 화면에 표시하지 않고 Tunnel 토큰을 묻습니다.

| 명령 | 동작 |
| --- | --- |
| `gputw-mcp-cli web status` | 웹 액세스가 켜져 있는지와 설정을 표시합니다. |
| `gputw-mcp-cli web stop` | 웹 액세스를 중지합니다. |
| `gputw-mcp-cli web renew` | 다른 사람이 URL을 알게 되었을 수 있을 때 URL의 비밀 문자열을 바꿉니다. |

::: warning URL을 비밀번호처럼 다루세요
전체 URL을 가진 사람은 그 URL에 연결된 키를 사용할 수 있습니다. 필요 없을 때는 웹 액세스를 중지하세요.
:::

## 키와 데이터의 위치 {#where-keys-and-data-are}

| | Linux | macOS |
| --- | --- | --- |
| 이름 있는 키, URL의 비밀 문자열, Tunnel 토큰 | Secret Service(예: GNOME Keyring, KWallet, KeePassXC) | 로그인 키체인 |
| 데이터 폴더 | `~/.local/share/gputw-mcp` | `~/Library/Application Support/GPUtw-MCP` |

데이터 폴더에는 키 이름과 날짜, 웹 액세스 설정과 로그(`web-access.log`), Skill 프로젝트 목록, 다운로드한 `cloudflared`가 들어 있습니다. 본인 계정만 열 수 있으며 키 자체는 들어 있지 않습니다.

### macOS가 권한을 묻는 경우 {#keychain-permission}

키체인에 있는 키를 `gputw-mcp`가 사용해도 되는지 macOS가 물을 수 있습니다. 이름이 `gputw-mcp`인지 확인하고 macOS 암호를 입력한 다음 **항상 허용**을 선택하세요. **허용**을 선택하면 다음에 다시 묻습니다.

업데이트하면 프로그램이 바뀌므로 macOS가 키마다 한 번 더 묻습니다. 질문이 답을 기다리는 동안 AI 도구가 연결을 포기할 수 있으므로 먼저 터미널에서 답하세요.

```sh
gputw-mcp-cli key check --all
gputw-mcp-cli web status
```

두 번째 명령은 웹 액세스를 사용할 때만 필요합니다.

## 키 저장소가 없는 서버와 컨테이너 {#without-a-key-store}

서버, 컨테이너, WSL에는 보통 Secret Service가 없습니다. GPUtw MCP가 키를 스스로 파일에 쓰는 일은 없습니다. 이 경우 키와 웹 액세스 명령은 코드 `vault-unavailable`로 실패하며, 코드는 `--json`을 붙이면 표시됩니다.

대신 MCP 클라이언트의 구성에서 이 서버에 `GPUTW_API_KEY`를 설정하세요. 대부분의 클라이언트는 다음과 같은 JSON을 읽습니다.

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

Codex는 `~/.codex/config.toml`을 사용합니다.

```toml
[mcp_servers.gputw]
command = "/home/me/.local/opt/GPUtw-MCP/gputw-mcp"
args = ["--stdio"]
env = { GPUTW_API_KEY = "gputw_live_…" }
```

경로는 본인 폴더의 절대 경로로 바꾸세요.

::: warning 구성 파일의 키는 평문입니다
이 파일을 읽을 수 있는 프로그램은 모두 키도 읽을 수 있습니다. 권한을 최소한으로 줄인 키를 쓰고, 본인만 파일을 읽을 수 있게 하고(`chmod 600`), 절대 커밋하지 마세요.
:::

| 키 저장소가 없을 때 | |
| --- | --- |
| 사용 가능 | `GPUTW_API_KEY`를 설정한 `--stdio`, 또는 키 없이 공개 카탈로그 조회. Skill. `--check-updates` |
| 사용 불가 | 이름 있는 키, 기본 키, `--key <name>`, 웹 액세스 |

Linux 데스크톱에서 같은 코드가 나오면 실행 중인 Secret Service가 없거나 잠긴 상태라는 뜻입니다. GNOME Keyring, KWallet, KeePassXC 중 하나를 시작하거나 설치하고, Secret Service 통합 설정이 있으면 켠 다음 잠금을 해제하세요. Mac에서는 로그인 키체인이 잠겨 있거나, 권한이 거부되었거나, SSH로 접속했을 때처럼 macOS가 물어볼 수 없다는 뜻입니다.

## 메시지 {#messages}

Linux와 macOS에는 알림이 없습니다. 키가 거부되었거나 만료일이 지났거나 만료일이 가까울 때, 또는 `--key`로 지정한 키가 없는 등의 이유로 연결을 거부할 때 런처는 표준 오류에 메시지를 한 줄 씁니다. MCP 클라이언트는 보통 이 메시지를 해당 서버의 로그에 남깁니다. 기본 키를 읽을 수 없으면 연결이 키 없이 시작되고, 그 사실을 한 줄로 알립니다.

연결이 시작되지 않거나 계정 관련 도구가 작동하지 않으면 그 로그를 보거나 터미널에서 확인하세요.

```sh
gputw-mcp-cli key resolve
gputw-mcp-cli key list --check
```

메시지는 번체 중국어 또는 영어로 표시됩니다. 언어는 `LC_ALL`, `LC_MESSAGES`, `LANG` 순서로 정해지며, 어느 것도 언어를 지정하지 않으면 macOS에서는 시스템의 선호 언어를 따릅니다.

## 업데이트 {#update}

Linux와 macOS에서는 GPUtw MCP가 스스로 업데이트하지 않습니다. 새 버전이 있는지 보려면 다음을 실행합니다.

```sh
~/.local/opt/GPUtw-MCP/gputw-mcp --check-updates
```

출력에서 `app`이 이 앱입니다. 업데이트 방법은 다음과 같습니다.

1. AI 도구를 닫고 `gputw-mcp-cli web stop`을 실행합니다.
2. [설치](#install)의 설명대로 새 패키지를 다운로드하고 확인합니다. 아직 압축을 풀지는 마세요.
3. `platform`을 설정한 터미널에서 폴더 전체를 교체합니다. 이전 폴더 위에 압축을 풀지 마세요.

   ```sh
   cd ~/.local/opt
   rm -rf GPUtw-MCP
   tar -xzf "GPUtw-MCP-$platform.tar.gz"
   rm "GPUtw-MCP-$platform.tar.gz"
   ```

4. macOS에서는 [키에 관한 질문에 답합니다](#keychain-permission).
5. Tunnel을 사용한다면 `gputw-mcp-cli web download`를 실행합니다. 새 버전에는 다른 `cloudflared`가 필요할 수 있습니다.
6. AI 도구를 다시 열고 `gputw-mcp-cli skill update --all`로 프로젝트의 Skill을 업데이트합니다.

경로가 그대로이므로 AI 도구를 다시 등록할 필요가 없습니다. 키와 설정은 이 폴더에 없으므로 그대로 유지됩니다.

## 제거 {#remove}

1. 웹 액세스를 중지하고 Tunnel 토큰과 키를 제거합니다. `key list`에 표시되는 이름마다 `key remove`를 실행하세요.

   ```sh
   gputw-mcp-cli web stop
   gputw-mcp-cli web token --clear
   gputw-mcp-cli key list
   gputw-mcp-cli key remove school
   ```

2. `codex mcp remove gputw`, `claude mcp remove --scope user gputw`, `agy mcp remove gputw` 중 해당하는 명령으로 AI 도구에서 등록을 제거합니다.
3. 프로그램, 링크, 데이터 폴더를 삭제합니다.

   Linux:

   ```sh
   rm -rf ~/.local/opt/GPUtw-MCP ~/.local/share/gputw-mcp
   rm -f ~/.local/bin/gputw-mcp ~/.local/bin/gputw-mcp-cli
   ```

   macOS:

   ```sh
   rm -rf ~/.local/opt/GPUtw-MCP ~/Library/Application\ Support/GPUtw-MCP
   rm -f ~/.local/bin/gputw-mcp ~/.local/bin/gputw-mcp-cli
   ```

프로젝트에 있는 Skill 사본은 남습니다. 웹 액세스를 사용한 적이 있다면 URL의 비밀 문자열도 키 저장소에 남지만, 프로그램이 없으면 아무것도 열 수 없습니다. 제거한 키는 GPUtw에서 폐기할 때까지 GPUtw에서 계속 유효합니다.
