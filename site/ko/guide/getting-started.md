# 빠른 시작

GPUtw MCP for Windows는 GPUtw 공식 MCP 서버용 포터블 런처입니다. MCP 클라이언트가 연결하면 Rust로 만든 런처가 서버를 시작하고, 알림 영역 아이콘 하나로 상태를 확인하고 서버를 종료하거나 업데이트를 확인할 수 있게 합니다. 패키지에는 공식 서버와 서버가 사용하는 Node.js 런타임이 들어 있으므로 따로 설치할 것이 없습니다.

이 페이지는 Windows용입니다. 다른 시스템은 [Linux와 macOS](./linux-macos)를 참고하세요.

## 설치 {#install}

1. GitHub의 최신 릴리스에서 `GPUtw-MCP-windows-x64-setup.exe`를 다운로드합니다. 이 사이트 상단의 **다운로드** 메뉴에서 연결됩니다.
2. 설치 프로그램을 실행합니다. 현재 Windows 계정 전용으로 `%LOCALAPPDATA%\Programs\GPUtw-MCP`에 설치되며 관리자 권한이 필요 없습니다. 시작 메뉴에 **GPUtw MCP Manager**가 추가됩니다.
3. 마지막 페이지에서 **GPUtw MCP Manager를 열어…** 항목을 선택한 상태로 마칩니다. 관리 창이 키 추가와 AI 도구 연결을 안내합니다.

::: tip "Windows의 PC 보호" 화면이 나타나면
설치 프로그램에 코드 서명이 없어 SmartScreen이 경고할 수 있습니다. SHA-256을 릴리스 노트의 값과 비교하고, 일치하면 **추가 정보**, **실행**을 차례로 선택하세요.

```powershell
Get-FileHash .\GPUtw-MCP-windows-x64-setup.exe
```
:::

### 포터블 ZIP {#portable-zip}

설치하지 않고 사용하려면 대신 `GPUtw-MCP-windows-x64.zip`을 다운로드합니다. 압축을 풀고 `GPUtw-MCP` 폴더 전체를 함께 유지합니다. 본인만 쓸 수 있는 위치에 두세요([보안 참고 사항](./security) 참고).

::: warning 임시 폴더에서 실행하지 마세요
ZIP 파일 안에서 바로 또는 임시 폴더에서 런처를 실행하면 GPUtw MCP Manager가 경고를 표시하고 등록 명령을 복사할 수 없게 합니다. 먼저 폴더 전체를 영구적인 위치에 압축 해제하세요.
:::

### 업데이트 {#update}

새 버전이 나오면 GPUtw MCP가 알림을 표시합니다. 알림을 클릭하거나, 알림 영역 메뉴에서 **Update to …** 항목을 선택하거나, GPUtw MCP Manager에서 **Update…** 버튼을 누르세요. 확인하면 GPUtw MCP가 설치 프로그램을 다운로드하고 서명을 검사한 뒤 실행합니다. 업데이트가 끝나면 GPUtw MCP Manager가 다시 열립니다.

포터블 ZIP을 사용하거나 현재 버전에 **Update…** 버튼이 없는 경우 등에는 새 버전의 설치 프로그램을 직접 다운로드해 실행할 수도 있습니다.

설치 프로그램은 같은 폴더의 프로그램을 교체하므로 AI 도구 등록은 그대로 쓸 수 있고 키도 유지됩니다. GPUtw MCP를 사용 중이면 먼저 확인을 받은 뒤 로컬 연결을 중지합니다. 완료 후 AI 도구를 다시 시작하세요. 클라우드 GPU 인스턴스는 계속 실행됩니다.

이전에 포터블 ZIP을 사용했다면 경로가 달라지므로, 설치한 런처를 AI 도구에 다시 등록하세요.

### 제거 {#uninstall}

Windows의 **설정** > **앱** > **설치된 앱**에서 **GPUtw MCP for Windows**를 제거합니다. 다음 항목은 남습니다.

- 이름 있는 키와 프로젝트에 설치한 Skill. 키도 삭제하려면 먼저 GPUtw MCP Manager에서 제거하세요.
- AI 도구의 등록. `codex mcp remove gputw`, `claude mcp remove --scope user gputw` 또는 `agy mcp remove gputw`로 제거합니다.
- `%LOCALAPPDATA%\GPUtw-MCP`에 있는 런처 데이터(키 이름과 날짜, Skill 프로젝트 목록, 상태 캐시). 키를 제거한 뒤에는 이 폴더를 삭제해도 됩니다.

## AI 도구에 등록 {#register-with-your-ai-tool}

GPUtw MCP Manager에서 **Connect to AI tool…** 버튼을 누르면 등록 명령이 표시됩니다. 직접 등록하려면 PowerShell을 열고 프로그램 폴더로 이동합니다. 포터블 ZIP을 사용한다면 압축을 푼 폴더로 이동하세요.

```powershell
cd "$env:LOCALAPPDATA\Programs\GPUtw-MCP"
```

그런 다음 사용하는 AI 도구에 런처를 등록합니다.

Codex:

```powershell
codex mcp add gputw '--' (Join-Path $PWD 'gputw-mcp.exe') --stdio
```

Claude Code:

```powershell
claude mcp add --scope user gputw '--' (Join-Path $PWD 'gputw-mcp.exe') --stdio
```

Antigravity CLI (`agy`):

```powershell
agy mcp add gputw '--' (Join-Path $PWD 'gputw-mcp.exe') --stdio
```

등록을 확인하려면 `codex mcp get gputw`, `claude mcp get gputw` 또는 `agy mcp list`를 실행합니다.

Claude Code는 기존 등록을 덮어쓰지 않습니다. 경로나 키를 바꾸려면 먼저 `claude mcp remove --scope user gputw`를 실행한 뒤 다시 등록하세요. `--scope user`를 지정하면 모든 폴더에서 이 서버를 사용할 수 있습니다.

AI 도구를 다시 시작한 뒤 `list-gpus`로 공개 GPU 카탈로그를 조회해 달라고 요청합니다.

다른 stdio MCP 클라이언트에서는 명령을 `gputw-mcp.exe`의 절대 경로로 지정하고, 인수에 `--stdio`를 넣습니다.

## GPUtw MCP Manager 열기 {#open-gputw-mcp-manager}

시작 메뉴에서 **GPUtw MCP Manager**를 열거나 `gputw-mcp.exe`를 두 번 클릭합니다. **Keys** 탭에서는 API 키와 그 키를 사용 중인 연결을 관리하고, **Skill** 탭에서는 프로젝트에 GPUtw Skill을 설치합니다. **Browser AI** 탭에서는 브라우저 AI용 URL을 만듭니다.

::: info 참고
앱 화면은 영어로 표시됩니다.
:::

<figure class="doc-figure">

![GPUtw MCP Manager의 Keys 탭](/screenshots/en/manager-keys.png)

<figcaption>GPUtw MCP Manager의 Keys 탭</figcaption>
</figure>

관리 창이 처음 단계를 안내합니다.

1. **키 추가**: **Add key…** 버튼을 클릭하고 GPUtw에서 만든 키를 붙여 넣습니다.
2. **AI 도구에 연결**: **Connect to AI tool…** 버튼을 클릭하고 PowerShell에서 등록 명령을 실행합니다.
3. **사용해 보기**: AI 도구를 다시 열고 GPUtw 인스턴스 목록을 보여 달라고 요청합니다.

공개 카탈로그 조회는 키 없이 작동합니다. 계정 관련 도구에는 키가 필요합니다. [API 키](./api-keys)를 참고하세요.

## 다음 단계 {#next-steps}

- [API 키](./api-keys): 이름 있는 키, 기본 키, 연결이 어떤 키를 사용하는지 설명합니다.
- [GPUtw Skill](./skill): AI 어시스턴트에 GPUtw 사용법을 가르칩니다.
- [브라우저 AI](./web-access): claude.ai, ChatGPT 등에서 쓰는 URL.
- [알림 영역](./notification-area): 아이콘과 메뉴에 표시되는 내용을 설명합니다.
