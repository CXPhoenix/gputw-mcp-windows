[![GPUtw MCP for Windows 배너](assets/banner.png)](#빠른-시작)

# GPUtw MCP for Windows

[English](README.md) · [繁體中文](README.zh-TW.md) · [日本語](README.ja.md) · **한국어**

[![Windows x64](https://img.shields.io/badge/Windows-x64-1769e0?style=flat-square)](#빠른-시작)
[![Rust MSVC](https://img.shields.io/badge/Rust-MSVC-d04a22?style=flat-square&logo=rust&logoColor=white)](https://cxphoenix.github.io/gputw-mcp-windows/ko/reference/build-and-test)
[![MCP stdio](https://img.shields.io/badge/MCP-stdio-147d85?style=flat-square)](https://cxphoenix.github.io/gputw-mcp-windows/ko/reference/architecture)
[![GPUtw 공식 저장소](https://img.shields.io/badge/Upstream-GPUtw-2555b3?style=flat-square)](https://github.com/GPUtw-ai/GPUtw-Skill/releases)

GPUtw 공식 MCP 서버를 Windows에서 실행하는 포터블 런처입니다. MCP 클라이언트가 연결하면 Rust로 만든 런처가 서버를 시작합니다. 알림 영역 아이콘 하나로 연결 상태를 확인하고 서버를 종료하거나 업데이트를 확인할 수 있습니다. 배포용 압축 파일에는 공식 서버와 서버 실행에 필요한 Node.js가 들어 있습니다. [Linux와 macOS](#linux와-macos)에서도 실행되며 명령줄로 관리합니다.

> [!IMPORTANT]
> **비공식 애플리케이션입니다.** 이 프로젝트는 GPUtw가 만들거나 보증하거나 지원하지 않으며, GPUtw 공식 MCP 서버를 Windows, Linux, macOS용으로 패키징한 것입니다. GPUtw 플랫폼이나 MCP 서버 자체의 문제는 GPUtw에 문의하세요.

## 빠른 시작

1. [최신 릴리스](https://github.com/CXPhoenix/gputw-mcp-windows/releases/latest)에서 `GPUtw-MCP-windows-x64-setup.exe`를 다운로드해 실행합니다. 현재 Windows 계정용으로 `%LOCALAPPDATA%\Programs\GPUtw-MCP`에 설치되며 관리자 권한이 필요 없습니다. 포터블 버전을 쓰려면 대신 `GPUtw-MCP-windows-x64.zip`의 압축을 풀고, 파일을 옮길 때는 `GPUtw-MCP` 폴더 전체를 옮기세요.
2. 그 폴더에서 PowerShell을 열고 사용하는 AI 도구에 런처를 등록합니다.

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

3. AI 도구를 다시 시작한 뒤 `list-gpus`로 공개 GPU 카탈로그를 조회해 달라고 요청합니다. 다른 stdio MCP 클라이언트에서는 명령을 `gputw-mcp.exe`의 절대 경로로 지정하고, 인수에 `--stdio`를 넣습니다.

### Linux와 macOS

Linux(x64와 arm64, glibc 2.28 이상)와 macOS(Intel과 Apple Silicon)용 패키지도 있습니다. 로컬 연결, 이름 있는 키, GPUtw Skill, 웹 액세스를 쓸 수 있지만 알림 영역 아이콘, GPUtw MCP Manager, 앱 안에서의 업데이트는 없습니다. 터미널에서 설치하며, 방법은 [Linux와 macOS](https://cxphoenix.github.io/gputw-mcp-windows/ko/guide/linux-macos)를 참고하세요.

## 문서

앱 화면을 포함한 전체 문서는 **[https://cxphoenix.github.io/gputw-mcp-windows/ko/](https://cxphoenix.github.io/gputw-mcp-windows/ko/)** 에 있습니다. 모든 페이지를 Markdown 또는 PDF로 내려받을 수 있고, 상단의 "다운로드" 메뉴에서 전체 문서를 한 파일로 받을 수 있습니다.

- [빠른 시작](https://cxphoenix.github.io/gputw-mcp-windows/ko/guide/getting-started)
- [Linux와 macOS](https://cxphoenix.github.io/gputw-mcp-windows/ko/guide/linux-macos)
- [API 키](https://cxphoenix.github.io/gputw-mcp-windows/ko/guide/api-keys)
- [GPUtw Skill](https://cxphoenix.github.io/gputw-mcp-windows/ko/guide/skill)
- [브라우저 AI(MCP URL)](https://cxphoenix.github.io/gputw-mcp-windows/ko/guide/web-access)
- [알림 영역](https://cxphoenix.github.io/gputw-mcp-windows/ko/guide/notification-area)
- [보안 참고 사항](https://cxphoenix.github.io/gputw-mcp-windows/ko/guide/security)
- [명령줄](https://cxphoenix.github.io/gputw-mcp-windows/ko/reference/cli)
- [구조](https://cxphoenix.github.io/gputw-mcp-windows/ko/reference/architecture)
- [업스트림 업데이트](https://cxphoenix.github.io/gputw-mcp-windows/ko/reference/upstream-updates)
- [빌드와 테스트](https://cxphoenix.github.io/gputw-mcp-windows/ko/reference/build-and-test)
- [변경 기록](https://cxphoenix.github.io/gputw-mcp-windows/ko/changelog)

## 라이선스 및 출처 표기

배포 패키지의 `licenses/` 폴더에는 GPUtw MCP, Node.js, 번들 의존성의 라이선스와 고지 사항이 들어 있습니다. 별도로 유지 관리하는 런처는 [MIT 라이선스](LICENSE)로 배포됩니다.

## 작성자

CXPh03n1x (FHSH)

## AI 사용 고지

이 프로젝트는 Codex와 Claude의 도움을 받아 제작했습니다.

## 기여하기

Issue나 Pull Request를 열기 전에 [CONTRIBUTING.md](CONTRIBUTING.md)를 읽어 주세요. 보안 취약점은 [SECURITY.md](SECURITY.md)에 따라 신고해 주세요. 모든 참여자는 [행동 강령](CODE_OF_CONDUCT.md)을 따릅니다.
