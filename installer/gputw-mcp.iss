; Built by package-installer.ps1, which passes:
;   PackageDir   the extracted GPUtw-MCP folder to install
;   AppVersion   the version that package reports
;   ChineseIsl   the pinned Traditional Chinese translation of Inno Setup
;   Instance     optional: an isolated test group (see tray/src/instance.rs)

#if Ver < EncodeVer(6, 6, 0) || Ver >= EncodeVer(7, 0, 0)
  #error Inno Setup 6.6 or a later 6.x version is required.
#endif
#ifndef Instance
  #define Instance ""
#endif
#define Suffix Instance == "" ? "" : "." + Instance
#define AppTitle "GPUtw MCP for Windows" + Suffix
; Explorer and Setup do not pass on the test group. Only builds for update tests accept this.
#define GroupArgument Instance == "" ? "" : " --instance " + Instance
#define RepoUrl "https://github.com/CXPhoenix/gputw-mcp-windows"

[Setup]
; Never change AppId: Windows and later installers recognize an existing installation by it.
AppId={{8F0B5C1E-6D0B-4C0E-9A53-2B7C4D1E7A46}{#Suffix}
AppName={#AppTitle}
AppVersion={#AppVersion}
AppPublisher=CXPh03n1x (FHSH)
AppPublisherURL={#RepoUrl}
AppSupportURL={#RepoUrl}/issues
AppUpdatesURL={#RepoUrl}/releases
VersionInfoVersion={#AppVersion}
MinVersion=10.0
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; Per user, never elevated: only this account can write to the folder, and keys and MCP
; registrations are per user too.
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\GPUtw-MCP{#Suffix}
; No folder page: other accounts can often write to folders outside the user's profile. /DIR
; still works.
DisableDirPage=yes
DisableWelcomePage=no
; Cancelling halfway through an update would leave a mix of two versions.
AllowCancelDuringInstall=no
DisableProgramGroupPage=yes
; Restart Manager cannot end a stdio session cleanly, and Uninstall does not use it.
; StopRunning does this for both.
CloseApplications=no
UninstallDisplayName={#AppTitle}
UninstallDisplayIcon={app}\gputw-mcp.exe
SetupIconFile=..\assets\gputw-mcp.ico
WizardStyle=modern dynamic
WizardSmallImageFile=..\assets\gputw-mcp.png
WizardSmallImageFileDynamicDark=..\assets\gputw-mcp.png
; Test groups trade size for a quick build.
Compression={#Instance == "" ? "lzma2/max" : "lzma2/fast"}
SolidCompression=yes
OutputBaseFilename=GPUtw-MCP-windows-x64-setup{#Suffix}

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "zhTW"; MessagesFile: "{#ChineseIsl}"
Name: "ja"; MessagesFile: "compiler:Languages\Japanese.isl"
Name: "ko"; MessagesFile: "compiler:Languages\Korean.isl"

[Messages]
en.WelcomeLabel2=This will install [name/ver] on your computer, for your Windows account only.%n%nUnofficial application: this project is not made, endorsed or supported by GPUtw. It only packages the official GPUtw MCP server for Windows.
zhTW.WelcomeLabel2=這個安裝程式將會安裝 [name/ver] 到您的電腦，只供您目前的 Windows 帳號使用。%n%n非官方應用程式：本專案並非由 GPUtw 開發、背書或提供支援，只是把 GPUtw 官方 MCP 伺服器包裝成 Windows 版本。
ja.WelcomeLabel2=[name/ver] をこのコンピューターにインストールします。使用できるのは現在の Windows アカウントだけです。%n%n非公式アプリケーションです。本プロジェクトは GPUtw が開発・承認・サポートしているものではなく、GPUtw 公式 MCP サーバーを Windows 向けにパッケージしたものです。
ko.WelcomeLabel2=[name/ver]을(를) 이 컴퓨터에 현재 Windows 계정 전용으로 설치합니다.%n%n비공식 애플리케이션입니다. 이 프로젝트는 GPUtw가 만들거나 보증하거나 지원하지 않으며, GPUtw 공식 MCP 서버를 Windows용으로 패키징한 것입니다.
en.ConfirmUninstall=Are you sure you want to remove %1?%n%nYour saved API keys and the Skill copies in your projects are kept. AI tools stay registered until you remove the "gputw" MCP server from them.
zhTW.ConfirmUninstall=您確定要移除 %1 嗎？%n%n已儲存的金鑰與專案中的 Skill 副本都會保留。AI 工具中的登錄也不會自動移除，請自行從 AI 工具移除名為「gputw」的 MCP 伺服器。
ja.ConfirmUninstall=%1 を削除します。よろしいですか？%n%n保存済みの API キーと、プロジェクトに導入した Skill は残ります。AI ツールへの登録も残るため、「gputw」という MCP サーバーを AI ツールから削除してください。
ko.ConfirmUninstall=%1을(를) 제거하시겠습니까?%n%n저장된 API 키와 프로젝트에 설치한 Skill은 그대로 남습니다. AI 도구의 등록도 남으므로 AI 도구에서 "gputw" MCP 서버를 직접 제거하세요.

[CustomMessages]
en.ManagerName=GPUtw MCP Manager
zhTW.ManagerName=GPUtw MCP 管理
ja.ManagerName=GPUtw MCP Manager
ko.ManagerName=GPUtw MCP Manager
en.OpenManager=Open GPUtw MCP Manager to add a key and connect an AI tool
zhTW.OpenManager=開啟「GPUtw MCP 管理」，新增金鑰並連接 AI 工具
ja.OpenManager=GPUtw MCP Manager を開いて、キーの追加と AI ツールへの接続を行う
ko.OpenManager=GPUtw MCP Manager를 열어 키를 추가하고 AI 도구에 연결
en.StopRunning=GPUtw MCP is in use. Continuing closes GPUtw MCP Manager and stops the local MCP connections of your AI tools and web access for browser AI; cloud GPU instances keep running.
zhTW.StopRunning=GPUtw MCP 正在使用中。繼續的話會關閉「GPUtw MCP 管理」，並停止 AI 工具在本機的 MCP 連線與瀏覽器存取；雲端 GPU 執行個體會繼續執行。
ja.StopRunning=GPUtw MCP は使用中です。続行すると GPUtw MCP Manager を閉じ、AI ツールのローカル MCP 接続とブラウザー AI 用の Web アクセスを停止します。クラウドの GPU インスタンスは動作し続けます。
ko.StopRunning=GPUtw MCP를 사용 중입니다. 계속하면 GPUtw MCP Manager를 닫고 AI 도구의 로컬 MCP 연결과 브라우저 AI용 웹 액세스를 중지합니다. 클라우드 GPU 인스턴스는 계속 실행됩니다.
en.Reconnect=Restart your AI tools afterwards to connect again. If you use web access, start it again in GPUtw MCP Manager; a temporary URL will change.
zhTW.Reconnect=完成後請重新開啟 AI 工具，才能再次連線。如果有使用瀏覽器存取，請到「GPUtw MCP 管理」重新啟動；臨時網址會更換。
ja.Reconnect=再び接続するには、完了後に AI ツールを再起動してください。Web アクセスを使っている場合は、GPUtw MCP Manager で起動し直してください。一時的な URL は変わります。
ko.Reconnect=다시 연결하려면 완료 후 AI 도구를 다시 시작하세요. 웹 액세스를 사용 중이라면 GPUtw MCP Manager에서 다시 시작하세요. 임시 URL은 바뀝니다.
en.StillRunning=GPUtw MCP is still in use. Close your AI tools, GPUtw MCP Manager and any gputw-mcp-cli command, then try again.
zhTW.StillRunning=GPUtw MCP 仍在使用中。請關閉 AI 工具、「GPUtw MCP 管理」與執行中的 gputw-mcp-cli 指令，然後再試一次。
ja.StillRunning=GPUtw MCP はまだ使用中です。AI ツール、GPUtw MCP Manager、実行中の gputw-mcp-cli コマンドを終了してから、もう一度お試しください。
ko.StillRunning=GPUtw MCP를 아직 사용 중입니다. AI 도구, GPUtw MCP Manager, 실행 중인 gputw-mcp-cli 명령을 종료한 뒤 다시 시도하세요.

[InstallDelete]
; These folders hold versioned file names, so an update would leave old ones behind. Only
; clear them in a folder that already holds this package.
Type: filesandordirs; Name: "{app}\licenses"; Check: IsPackageFolder
Type: filesandordirs; Name: "{app}\skill"; Check: IsPackageFolder
; The shortcut is named in the language of the installation it came from.
Type: files; Name: "{autoprograms}\GPUtw MCP Manager{#Suffix}.lnk"
Type: files; Name: "{autoprograms}\GPUtw MCP 管理{#Suffix}.lnk"

[Dirs]
; The launcher's data folder (tray/src/data.rs). When a packaged (MSIX) AI tool is the first
; to create it, Windows can redirect it to a copy that nothing outside that tool sees.
Name: "{localappdata}\GPUtw-MCP"

[Files]
Source: "{#PackageDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs

[UninstallDelete]
; The program that web access downloads (tray/src/web/cloudflared.rs). Settings and keys stay.
Type: filesandordirs; Name: "{localappdata}\GPUtw-MCP\{#Instance == "" ? "" : Instance + "\"}cloudflared"

[Icons]
Name: "{autoprograms}\{cm:ManagerName}{#Suffix}"; Filename: "{app}\gputw-mcp.exe"

; Lets Explorer start the updater (tray/src/update/install.rs).
Name: "{app}\update"; Filename: "{app}\gputw-mcp.exe"; Parameters: "--update{#GroupArgument}"

[Run]
; After an in-app update. `nowait`, because Setup would otherwise stay open with the window.
Filename: "{app}\gputw-mcp.exe"; Parameters: "--updated{#GroupArgument}"; Flags: nowait; Check: IsInAppUpdate
Filename: "{app}\gputw-mcp.exe"; Description: "{cm:OpenManager}"; Flags: postinstall nowait skipifsilent

[Code]
const
  WM_CLOSE = $0010;
  STOP_ATTEMPTS = 50;
  STOP_INTERVAL_MS = 200;

var
  { Held while files change, so AI tools that reconnect are refused instead of locking them. }
  Closing: THandle;

function CreateEvent(Security: Cardinal; ManualReset, InitialState: BOOL; Name: String): THandle;
  external 'CreateEventW@kernel32.dll stdcall';
function SetEvent(Event: THandle): BOOL;
  external 'SetEvent@kernel32.dll stdcall';
function CloseHandle(Handle: THandle): BOOL;
  external 'CloseHandle@kernel32.dll stdcall';

function IsInAppUpdate: Boolean;
begin
  Result := ExpandConstant('{param:INAPPUPDATE|0}') = '1';
end;

function IsPackageFolder: Boolean;
begin
  Result := FileExists(ExpandConstant('{app}\gputw-mcp.exe')) and
    FileExists(ExpandConstant('{app}\upstream.json'));
end;

{ Windows refuses write access to the file of a running program. }
function InUse(Name: String): Boolean;
var
  Path: String;
begin
  Result := False;
  Path := ExpandConstant('{app}\') + Name;
  if FileExists(Path) then
    try
      TFileStream.Create(Path, fmOpenReadWrite or fmShareDenyNone).Free;
    except
      Result := True;
    end;
end;

function PackageInUse: Boolean;
begin
  Result := InUse('gputw-mcp.exe') or InUse('gputw-mcp-cli.exe') or InUse('runtime\node.exe');
end;

{ The same request as "Stop GPUtw MCP" in the tray menu: every connection of this Windows
  session waits on this event (tray/src/session.rs). }
procedure RequestStop;
var
  Manager: HWND;
begin
  if Closing = 0 then
    Closing := CreateEvent(0, True, False, 'Local\GPUtwMcp.Closing{#Suffix}');
  if Closing <> 0 then
    SetEvent(Closing);
  Manager := FindWindowByClassName('GPUtwMcpManager{#Suffix}');
  if Manager <> 0 then
    PostMessage(Manager, WM_CLOSE, 0, 0);
end;

procedure AllowConnections;
begin
  if Closing <> 0 then
    CloseHandle(Closing);
  Closing := 0;
end;

{ False when the user declines or something still uses the installed files. }
function StopRunning: Boolean;
var
  Attempt: Integer;
  Question: String;
begin
  Result := not PackageInUse;
  if Result then
    exit;
  Question := CustomMessage('StopRunning');
  if not IsUninstaller then
    Question := Question + #13#10#13#10 + CustomMessage('Reconnect');
  if SuppressibleMsgBox(Question, mbConfirmation, MB_OKCANCEL, IDOK) <> IDOK then
    exit;
  for Attempt := 1 to STOP_ATTEMPTS do begin
    RequestStop;
    Sleep(STOP_INTERVAL_MS);
    Result := not PackageInUse;
    if Result then
      exit;
  end;
  AllowConnections;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  if not StopRunning then
    Result := CustomMessage('StillRunning');
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
    AllowConnections;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if (CurUninstallStep = usUninstall) and not StopRunning then begin
    SuppressibleMsgBox(CustomMessage('StillRunning'), mbError, MB_OK, IDOK);
    Abort;
  end;
  if CurUninstallStep = usPostUninstall then
    AllowConnections;
end;
