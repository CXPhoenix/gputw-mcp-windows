[CmdletBinding()]
param(
    [string]$OutputDirectory = 'dist',
    [switch]$SkipBuild,
    [switch]$VerifyUpstream
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$repo = $PSScriptRoot
. (Join-Path $repo 'upstream-assets.ps1')
$cache = Join-Path $repo '.npm-cache/portable-sources'
$dist = [IO.Path]::GetFullPath($OutputDirectory, $repo)
$package = Join-Path $dist 'GPUtw-MCP'
$manifest = Join-Path $repo 'tray/Cargo.toml'
$launcher = Join-Path $repo 'tray/target/release/gputw-mcp.exe'
$cli = Join-Path $repo 'tray/target/release/gputw-mcp-cli.exe'
$upstreamPath = Join-Path $repo 'upstream.json'
$upstream = Read-UpstreamPins $upstreamPath
$nodeVersion = $upstream.node.version

Push-Location $repo
try {
    $node = Get-OfficialAsset $cache "https://nodejs.org/dist/v$nodeVersion/win-x64/node.exe" 'node.exe' $upstream.node.sha256
    $files = [ordered]@{
        'gputw-mcp.exe' = $launcher
        'gputw-mcp-cli.exe' = $cli
        'runtime/node.exe' = $node
    }
    $files += Get-CommonPackageFiles $repo $cache $upstream
    if ($VerifyUpstream) {
        "Verified GPUtw MCP $($upstream.mcpVersion) ($($upstream.repoTag)), Node.js $nodeVersion, $($upstream.bundledNotices.Count) bundled license inventories, and $($upstream.skill.files.Count) Skill files."
        return
    }

    if (-not $SkipBuild) {
        & cargo build --locked --release --manifest-path $manifest
        if ($LASTEXITCODE -ne 0) { throw 'Rust build failed.' }
    }
    foreach ($binary in $launcher, $cli) {
        if (-not (Test-Path -LiteralPath $binary -PathType Leaf)) { throw "Missing launcher at $binary" }
        if ($SkipBuild -and (Get-Item -LiteralPath $binary).LastWriteTimeUtc -lt
            (Get-Item -LiteralPath $upstreamPath).LastWriteTimeUtc) {
            throw 'The launcher predates upstream.json. Rebuild before using -SkipBuild.'
        }
    }

    if ((& $cli --json --version | ConvertFrom-Json).PSObject.Properties['updateTest'] -or
        (& $launcher --version | Out-String) -match 'update test') {
        throw 'This is a build for update tests. Rebuild without the update-test feature.'
    }

    foreach ($relative in 'gputw-mcp.exe', 'gputw-mcp-cli.exe', 'runtime/node.exe') {
        $target = Join-Path $package $relative
        if ((Test-Path -LiteralPath $target -PathType Leaf) -and
            -not (Test-AssetHash $target (Get-FileHash -LiteralPath $files[$relative]).Hash)) {
            try { [IO.File]::Open($target, 'Open', 'Write', 'ReadWrite').Dispose() }
            catch { throw "Could not update $target. Close active GPUtw MCP connections or use -OutputDirectory." }
        }
    }

    $files += Get-RustLicenseFiles $manifest 'x86_64-pc-windows-msvc'

    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip = Join-Path $dist 'GPUtw-MCP-windows-x64.zip'
    $pending = "$zip.download"
    New-Item -ItemType Directory -Force -Path $package | Out-Null
    try {
        $archive = [System.IO.Compression.ZipFile]::Open($pending, 'Create')
        try {
            foreach ($relative in $files.Keys) {
                $source = $files[$relative]
                $target = Join-Path $package $relative
                New-Item -ItemType Directory -Force -Path (Split-Path -Parent $target) | Out-Null
                if (-not (Test-AssetHash $target (Get-FileHash -LiteralPath $source).Hash)) {
                    Copy-Item -LiteralPath $source -Destination $target -Force
                }
                [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile(
                    $archive, $source, "GPUtw-MCP/$relative", 'Optimal'
                ) | Out-Null
            }
        } finally {
            $archive.Dispose()
        }
        Move-Item -LiteralPath $pending -Destination $zip -Force
    } finally {
        if (Test-Path -LiteralPath $pending) { Remove-Item -LiteralPath $pending }
    }
    Get-Item -LiteralPath (Join-Path $package 'gputw-mcp.exe'), $zip | Select-Object FullName, Length
    "SHA-256 $((Get-FileHash -LiteralPath $zip).Hash)"
} finally {
    Pop-Location
}
