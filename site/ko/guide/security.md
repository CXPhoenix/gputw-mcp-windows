# 보안 참고 사항

- `GPUtw-MCP` 폴더는 본인만 쓸 수 있는 위치에 두세요. 이 폴더를 수정할 수 있는 사람은 런처나 포함된 Node.js를 바꿔치기할 수 있습니다. 설치 프로그램의 기본 폴더는 본인의 Windows 사용자 프로필 안에 있습니다.
- 런처는 공식 MCP를 시작하기 전에 `NODE_OPTIONS`, `NODE_PATH`, `NODE_COMPILE_CACHE`, `NODE_TLS_REJECT_UNAUTHORIZED`를 제거합니다. 자체 인증 기관을 쓰는 네트워크에서는 `NODE_EXTRA_CA_CERTS`를 사용하세요.
- Windows에서 `gputw-mcp.exe`와 `gputw-mcp-cli.exe`는 실행 중에 불러오는 DLL을 System32에서만 찾습니다. 모든 시스템에서 런처와 명령줄 도구는 API 키가 들어 있는 명령줄 인수는 거부하며, 키는 마지막 4자만 표시합니다.
- Skill 설치는 선택한 프로젝트 안의 `.claude\skills\gputw\`, `.claude\commands\gputw-*.md`, `.agents\skills\gputw\`에만 씁니다. 심볼릭 링크와 정션은 거부하며, 패키지의 각 Skill 파일을 `upstream.json`에 고정된 SHA-256과 대조합니다.
- [웹 액세스](./web-access)는 127.0.0.1에서만 연결을 기다리며, URL의 비밀 문자열이 맞지 않으면 아무 내용도 응답하지 않습니다. `upload-to-vault`와 `exec-in-instance`는 제공하지 않고, 허용하지 않는 한 [사용자 지정 이미지](./web-access#custom-images)를 거부하며, 이름 있는 키만 사용하며, URL의 비밀 문자열과 Tunnel 토큰은 Windows 자격 증명 관리자 또는 Linux나 macOS의 키 저장소에 보관합니다. cloudflared는 시작할 때마다 `cloudflared.json`에 고정된 SHA-256과 대조합니다. Windows에서는 실행 중인 파일을 잠가 변경도 막습니다. Linux와 macOS에서는 잠글 수 없으므로 본인만 쓸 수 있는 폴더에 둡니다.

## 키 보관 위치 {#where-keys-are-kept}

이름 있는 키는 파일이 아니라 현재 Windows 계정의 Windows 자격 증명 관리자에 저장됩니다. macOS에서는 로그인 키체인에, Linux에서는 Secret Service에 저장됩니다. 이런 저장소가 없어도 런처가 키를 스스로 파일에 쓰는 일은 없습니다([키 저장소가 없는 서버와 컨테이너](./linux-macos#without-a-key-store) 참고). 등록 명령에는 키 이름만 들어가고 키 자체는 절대 들어가지 않습니다.

Windows의 사용자 환경 변수 `GPUTW_API_KEY`는 키를 레지스트리에 평문으로 저장하고 실행하는 모든 프로그램에 전달합니다. 대신 이름 있는 키로 가져오세요([API 키](./api-keys#the-gputw-api-key-user-variable) 참고).

## 문제 보고 {#reporting-a-problem}

공유하는 로그에서 API 키와 계정별 데이터를 제거하세요. 버그 보고에 포함할 내용은 [빌드 및 테스트](../reference/build-and-test#contributing)를 참고하세요.
