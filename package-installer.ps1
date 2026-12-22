# Wraps the ZIP from package-windows.ps1 in an Inno Setup installer, so both hold the same files.
[CmdletBinding()]
param(
    [string]$OutputDirectory = 'dist',
    [string]$Zip = 'dist/GPUtw-MCP-windows-x64.zip',
    [string]$Iscc,
    # Builds an installer for an isolated test group instead of the real application.
    [ValidatePattern('^[A-Za-z0-9_-]{0,64}$')]
    [string]$Instance = ''
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$repo = $PSScriptRoot
. (Join-Path $repo 'upstream-assets.ps1')
$cache = Join-Path $repo '.npm-cache/portable-sources'
$dist = [IO.Path]::GetFullPath($OutputDirectory, $repo)
$archive = [IO.Path]::GetFullPath($Zip, $repo)
if (-not (Test-Path -LiteralPath $archive -PathType Leaf)) {
    throw "Missing $archive. Run package-windows.ps1 first."
}

if (-not $Iscc) {
    $Iscc = @(
        "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
        "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
        "$env:ProgramFiles\Inno Setup 6\ISCC.exe"
    ) | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } | Select-Object -First 1
    if (-not $Iscc) {
        throw 'Inno Setup 6 was not found. Install it with: winget install --id JRSoftware.InnoSetup -e'
    }
}

# Inno Setup 6 does not include Traditional Chinese. This revision of the unofficial
# translation has the same message names as Inno Setup 6.7.
$translation = Get-OfficialAsset $cache `
    'https://raw.githubusercontent.com/jrsoftware/issrc/316924a636781edecbc6e79576a78b97cc707c00/Files/Languages/Unofficial/ChineseTraditional.isl' `
    'InnoSetup-ChineseTraditional.isl' '384555b6b52f9d7ac7d36cf3f82d41fab57fbb0983983f1ef3866f97b5f2b668'

$staging = Join-Path ([IO.Path]::GetTempPath()) "gputw-mcp-installer-$([guid]::NewGuid().ToString('N'))"
try {
    Expand-Archive -LiteralPath $archive -DestinationPath $staging
    $package = Join-Path $staging 'GPUtw-MCP'
    $build = & (Join-Path $package 'gputw-mcp-cli.exe') --json --version | ConvertFrom-Json
    $version = $build.version
    if ($LASTEXITCODE -ne 0 -or $version -cnotmatch '^\d+\.\d+\.\d+$') {
        throw "Could not read the launcher version from $archive."
    }
    $test = $build.PSObject.Properties['updateTest'] -or
        (& (Join-Path $package 'gputw-mcp.exe') --version | Out-String) -match 'update test'
    if ($test -and -not $Instance) {
        throw "$archive holds a build for update tests, which takes updates from a local folder."
    }
    $source = [regex]::Match((Get-Content -Raw -LiteralPath (Join-Path $repo 'tray/Cargo.toml')), '(?m)^version = "([^"]+)"').Groups[1].Value
    $pins = (Get-FileHash -LiteralPath (Join-Path $repo 'upstream.json')).Hash
    if ($version -cne $source -or -not (Test-AssetHash (Join-Path $package 'upstream.json') $pins)) {
        throw "$archive (version $version) does not match this source. Run package-windows.ps1 first."
    }
    & $Iscc /Qp "/O$dist" "/DPackageDir=$package" "/DAppVersion=$version" `
        "/DChineseIsl=$translation" "/DInstance=$Instance" (Join-Path $repo 'installer/gputw-mcp.iss')
    if ($LASTEXITCODE -ne 0) { throw 'Inno Setup could not build the installer.' }
} finally {
    if (Test-Path -LiteralPath $staging) { Remove-Item -LiteralPath $staging -Recurse -Force }
}
$suffix = $Instance ? ".$Instance" : ''
$setup = Join-Path $dist "GPUtw-MCP-windows-x64-setup$suffix.exe"
Get-Item -LiteralPath $setup | Select-Object FullName, Length
"Version $version, SHA-256 $((Get-FileHash -LiteralPath $setup).Hash)"
