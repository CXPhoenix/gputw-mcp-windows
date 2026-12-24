# Builds the package for Linux or macOS. Needs PowerShell 7.4+, tar and Rust with the target
# below (rustup target add <target>). Linux also needs musl-gcc (package musl-tools on Debian
# and Ubuntu), macOS the Xcode command line tools.
[CmdletBinding()]
param(
    # The default is the platform of this computer.
    [ValidateSet('linux-x64', 'linux-arm64', 'macos-x64', 'macos-arm64')]
    [string]$Platform,
    [string]$OutputDirectory = 'dist',
    [switch]$SkipBuild,
    [switch]$VerifyUpstream
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$repo = $PSScriptRoot
. (Join-Path $repo 'upstream-assets.ps1')
$system = $IsLinux ? 'linux' : $IsMacOS ? 'macos' : 'windows'
$current = "$system-$([Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString().ToLowerInvariant())"
if (-not $Platform) {
    if ($current -cnotin 'linux-x64', 'linux-arm64', 'macos-x64', 'macos-arm64') {
        throw "There is no package for $current. Choose one with -Platform, or run package-windows.ps1 on Windows."
    }
    $Platform = $current
}
$target, $nodePlatform = switch ($Platform) {
    'linux-x64' { 'x86_64-unknown-linux-musl', 'linux-x64' }
    'linux-arm64' { 'aarch64-unknown-linux-musl', 'linux-arm64' }
    'macos-x64' { 'x86_64-apple-darwin', 'darwin-x64' }
    'macos-arm64' { 'aarch64-apple-darwin', 'darwin-arm64' }
}
$cache = Join-Path $repo '.npm-cache/portable-sources'
$dist = [IO.Path]::GetFullPath($OutputDirectory, $repo)
$package = Join-Path $dist "$Platform/GPUtw-MCP"
$manifest = Join-Path $repo 'tray/Cargo.toml'
$launcher = Join-Path $repo "tray/target/$target/release/gputw-mcp"
$upstreamPath = Join-Path $repo 'upstream.json'
$upstream = Read-UpstreamPins $upstreamPath
$nodeVersion = $upstream.node.version
$archives = $upstream.node['archives']
if (-not $archives -or $archives[$Platform] -notmatch '^[0-9a-f]{64}$') {
    throw "upstream.json must include the SHA-256 of the Node.js archive for $Platform."
}

Push-Location $repo
try {
    $nodeName = "node-v$nodeVersion-$nodePlatform"
    $nodeArchive = Get-OfficialAsset $cache "https://nodejs.org/dist/v$nodeVersion/$nodeName.tar.gz" "$nodeName.tar.gz" $archives[$Platform]
    $files = [ordered]@{
        'gputw-mcp' = $launcher
        'runtime/node' = Export-ArchiveEntry $nodeArchive "$nodeName/bin/node" (Join-Path $cache $nodeName)
    }
    $files += Get-CommonPackageFiles $repo $cache $upstream
    if ($Platform -clike 'linux-*') {
        # Rust links musl 1.2.3 into the launcher. This is the commit of its release.
        $files['licenses/musl-1.2.3-COPYRIGHT'] = Get-OfficialAsset $cache `
            'https://raw.githubusercontent.com/kraj/musl/7a43f6fea9081bdd53d8a11cef9e9fab0348c53d/COPYRIGHT' `
            'musl-1.2.3-COPYRIGHT' 'F9BC4423732350EB0B3F7ED7E91D530298476F8FEC0C6C427A1C04ADE22655AF'
    }
    if ($VerifyUpstream) {
        "Verified GPUtw MCP $($upstream.mcpVersion) ($($upstream.repoTag)), Node.js $nodeVersion for $Platform, $($upstream.bundledNotices.Count) bundled license inventories, and $($upstream.skill.files.Count) Skill files."
        return
    }
    if ($IsWindows) { throw 'Windows cannot store the file modes of this package. Run this script on Linux or macOS.' }

    if (-not $SkipBuild) {
        $library = & rustc --print target-libdir --target $target
        if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $library -PathType Container)) {
            throw "Rust cannot build for $target yet. Run: rustup target add $target"
        }
        if ($Platform -clike 'linux-*') {
            # ring and other crates contain C code, which must be built against musl as well.
            $compiler = "CC_$($target.Replace('-', '_'))"
            if (-not [Environment]::GetEnvironmentVariable($compiler)) {
                if ($Platform -cne $current) { throw "Set $compiler to a C compiler for $target." }
                if (-not (Get-Command musl-gcc -CommandType Application -ErrorAction Ignore)) {
                    throw 'musl-gcc was not found. Install it, for example with: sudo apt-get install musl-tools'
                }
                [Environment]::SetEnvironmentVariable($compiler, 'musl-gcc')
            }
            if ($Platform -ceq 'linux-arm64' -and -not $env:CFLAGS_aarch64_unknown_linux_musl) {
                # libdbus would otherwise call functions of libgcc, which Rust does not link here.
                $env:CFLAGS_aarch64_unknown_linux_musl = '-mno-outline-atomics'
            }
        }
        & cargo build --locked --release --target $target --manifest-path $manifest --bin gputw-mcp
        if ($LASTEXITCODE -ne 0) { throw 'Rust build failed.' }
    }
    if (-not (Test-Path -LiteralPath $launcher -PathType Leaf)) { throw "Missing launcher at $launcher" }
    if ($SkipBuild -and (Get-Item -LiteralPath $launcher).LastWriteTimeUtc -lt
        (Get-Item -LiteralPath $upstreamPath).LastWriteTimeUtc) {
        throw 'The launcher predates upstream.json. Rebuild before using -SkipBuild.'
    }
    # The build downloads less than cargo needs to describe every crate.
    & cargo fetch --locked --target $target --manifest-path $manifest
    if ($LASTEXITCODE -ne 0) { throw 'Could not download the Rust dependencies.' }
    $files += Get-RustLicenseFiles $manifest $target -BuiltOnly

    if (Test-Path -LiteralPath $package) { Remove-Item -LiteralPath $package -Recurse -Force }
    foreach ($relative in $files.Keys) {
        $destination = Join-Path $package $relative
        New-Item -ItemType Directory -Force -Path (Split-Path -Parent $destination) | Out-Null
        Copy-Item -LiteralPath $files[$relative] -Destination $destination
    }
    New-Item -ItemType SymbolicLink -Path (Join-Path $package 'gputw-mcp-cli') -Target 'gputw-mcp' | Out-Null
    # The same modes whatever the umask and the modes of the sources are.
    foreach ($item in @(Get-Item -LiteralPath $package) + @(Get-ChildItem -LiteralPath $package -Recurse -Force)) {
        if ($item.LinkType) { continue }
        $relative = [IO.Path]::GetRelativePath($package, $item.FullName)
        $executable = $item.PSIsContainer -or $relative -cin 'gputw-mcp', 'runtime/node'
        [IO.File]::SetUnixFileMode($item.FullName, $executable ? 0x1ED : 0x1A4) # 0755 : 0644
    }

    if ($Platform -ceq $current) {
        $build = & (Join-Path $package 'gputw-mcp-cli') --json --version | ConvertFrom-Json
        if ($LASTEXITCODE -ne 0) { throw 'The built launcher does not run.' }
        if ($build.PSObject.Properties['updateTest']) {
            throw 'This is a build for update tests. Rebuild without the update-test feature.'
        }
    }

    $archive = Join-Path $dist "GPUtw-MCP-$Platform.tar.gz"
    $pending = "$archive.download"
    # Entries must not name the user who built the package.
    $owner = (& $tar --version | Out-String) -match 'GNU tar' ?
        @('--owner=0', '--group=0', '--numeric-owner') :
        @('--uid', '0', '--gid', '0', '--uname', '', '--gname', '')
    # Without this, tar on macOS adds a ._ file for each file with extended attributes.
    $env:COPYFILE_DISABLE = '1'
    try {
        & $tar -czf $pending --format=ustar @owner -C (Split-Path -Parent $package) GPUtw-MCP
        if ($LASTEXITCODE -ne 0) { throw "Could not write $archive." }
        Move-Item -LiteralPath $pending -Destination $archive -Force
    } finally {
        if (Test-Path -LiteralPath $pending) { Remove-Item -LiteralPath $pending }
    }
    Get-Item -LiteralPath (Join-Path $package 'gputw-mcp'), $archive | Select-Object FullName, Length
    "SHA-256 $((Get-FileHash -LiteralPath $archive).Hash)"
} finally {
    Pop-Location
}
