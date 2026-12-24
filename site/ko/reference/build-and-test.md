# 빌드 및 테스트

Windows 패키지에는 Windows x64, Rust MSVC 툴체인, Windows SDK, PowerShell 7, Windows의 `tar.exe`를 사용합니다. 첫 빌드에서는 고정된 버전의 공식 배포 파일을 다운로드할 수 있어야 합니다.

```powershell
.\package-windows.ps1
cargo test --locked --manifest-path tray/Cargo.toml
python -m unittest discover -s tests -v
```

빌드 결과물은 `gputw-mcp.exe`와 `gputw-mcp-cli.exe`가 들어 있는 `dist/GPUtw-MCP`와 `dist/GPUtw-MCP-windows-x64.zip`입니다.

## Linux와 macOS {#linux-and-macos}

이 패키지들은 Linux 또는 macOS에서 빌드하며 PowerShell 7.4 이상, Rust, `tar`가 필요합니다. Linux에는 `musl-gcc`(Debian과 Ubuntu에서는 `musl-tools` 패키지)도, macOS에는 Xcode command line tools도 필요합니다. Rust 타깃은 처음에 한 번만 추가합니다. 예를 들어 `x86_64-unknown-linux-musl`이면 다음과 같습니다.

```sh
rustup target add x86_64-unknown-linux-musl
pwsh ./package-unix.ps1
```

`-Platform`을 붙이지 않으면 스크립트는 현재 컴퓨터의 플랫폼용으로 빌드하고 `dist/GPUtw-MCP-<platform>.tar.gz`를 만듭니다. 다른 타깃은 `aarch64-unknown-linux-musl`, `x86_64-apple-darwin`, `aarch64-apple-darwin`입니다.

## 설치 프로그램 {#installer}

설치 프로그램을 빌드하려면 [Inno Setup 6](https://jrsoftware.org/isinfo.php)이 필요하며, `winget install --id JRSoftware.InnoSetup -e`로 설치할 수 있습니다. 먼저 패키지를 빌드하세요. `package-installer.ps1`이 완성된 ZIP으로 `dist/GPUtw-MCP-windows-x64-setup.exe`를 만듭니다.

```powershell
.\package-installer.ps1
python -m unittest discover -s tests -p test_installer.py -v
```

설치 프로그램 테스트는 독립된 테스트 그룹용 설치 프로그램을 따로 빌드합니다. 이를 사용해 현재 Windows 계정에서 MCP 연결이 있을 때와 없을 때의 설치, 업데이트, 제거를 확인합니다. `test_in_app_update.py`는 테스트용 런처도 빌드하여 앱 안에서 업데이트합니다.

## 데스크톱 통합 테스트 {#desktop-integration-test}

데스크톱 통합 테스트에는 Python 3.10 이상과, 파일 탐색기가 실행 중인 대화형 Windows 세션이 필요합니다. 이 테스트는 MCP 초기화, 알림 영역 아이콘 등록, 여러 클라이언트를 사용한 종료, 재연결을 확인하고, 독립된 테스트 그룹에서 이름 있는 키도 확인합니다. 임시 프로젝트에서 Skill 설치, 수정, 업데이트도 수행합니다.

## 이 문서 {#this-documentation}

이 사이트는 `site/`에 있으며 VitePress로 빌드합니다. 빌드할 때 모든 언어에 대해 페이지마다, 그리고 문서 전체에 대해 Markdown 파일과 PDF 파일도 생성합니다.

```powershell
cd site
npm ci
npx playwright install chromium
npm run build
```

`site/scripts/capture-screenshots.py`는 독립된 테스트 그룹의 데모 데이터를 사용해 영어와 번체 중국어로 앱 스크린샷을 찍습니다.

## 기여하기 {#contributing}

버그를 보고할 때 런처 버전, 패키지에 포함된 `upstream.json`, 운영 체제와 버전, MCP 클라이언트, 재현 절차를 함께 제공하세요. 공유하는 로그에서 API 키와 계정별 데이터를 제거하세요. stdio 또는 알림 영역 아이콘을 변경했다면 제출하기 전에 데스크톱 통합 테스트를 실행하세요.

## 라이선스 및 출처 표기 {#license-and-attribution}

배포 패키지의 `licenses/` 폴더에는 GPUtw MCP, Node.js, 번들 의존성의 라이선스와 고지 사항이 들어 있습니다. 별도로 유지 관리하는 런처는 [MIT 라이선스](https://github.com/CXPhoenix/gputw-mcp-windows/blob/main/LICENSE)로 배포됩니다.
