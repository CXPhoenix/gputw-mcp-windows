# Shared by the packagers and the upstream release reviewer.

# The full path on Windows, because Git may put its GNU tar first, which reads C:\ as a remote host.
$tar = $IsWindows ? "$env:SystemRoot\System32\tar.exe" : 'tar'

function Test-AssetHash($File, $Hash, $Algorithm = 'SHA256') {
    return (Test-Path -LiteralPath $File -PathType Leaf) -and
        (Get-FileHash -LiteralPath $File -Algorithm $Algorithm).Hash -eq $Hash
}

function Get-OfficialAsset($Cache, $Url, $Name, $Hash, $Algorithm = 'SHA256') {
    New-Item -ItemType Directory -Force -Path $Cache | Out-Null
    $file = Join-Path $Cache $Name
    if ($Hash -and (Test-AssetHash $file $Hash $Algorithm)) { return $file }

    $pending = "$file.$([guid]::NewGuid().ToString('N')).download"
    try {
        Invoke-WebRequest -Uri $Url -OutFile $pending
        if ($Hash -and -not (Test-AssetHash $pending $Hash $Algorithm)) {
            throw "Invalid $Algorithm hash for $Url"
        }
        Move-Item -LiteralPath $pending -Destination $file -Force
    } finally {
        if (Test-Path -LiteralPath $pending) { Remove-Item -LiteralPath $pending }
    }
    return $file
}

function Get-OfficialNpmTarball($Cache, $Name, $Version, $Integrity) {
    if ($Name -cnotmatch '^(?:@[a-z0-9_.-]+/)?[a-z0-9_.-]+$' -or
        $Version -cnotmatch '^\d+\.\d+\.\d+(?:-[0-9a-zA-Z.-]+)?$' -or
        $Integrity -cnotmatch '^sha512-[A-Za-z0-9+/]{86}==$') {
        throw "Invalid pinned npm metadata for $Name@$Version."
    }
    $digest = [Convert]::ToHexString([Convert]::FromBase64String($Integrity.Substring(7)))
    $leaf = $Name.Split('/')[-1]
    $identifier = $Name.Replace('/', '-')
    Get-OfficialAsset $Cache "https://registry.npmjs.org/$Name/-/$leaf-$Version.tgz" "$identifier-$Version.tgz" $digest 'SHA512'
}

function Export-ArchiveEntry($Archive, $Entry, $Destination) {
    $info = [Diagnostics.ProcessStartInfo]::new($tar)
    $info.RedirectStandardOutput = $true
    $info.UseShellExecute = $false
    foreach ($argument in '-xOf', $Archive, $Entry) {
        $info.ArgumentList.Add($argument)
    }
    $pending = "$Destination.$([guid]::NewGuid().ToString('N')).download"
    try {
        $process = [Diagnostics.Process]::Start($info)
        try {
            $output = [IO.File]::Create($pending)
            try { $process.StandardOutput.BaseStream.CopyTo($output) }
            finally { $output.Dispose() }
            $process.WaitForExit()
            if ($process.ExitCode -ne 0 -or -not (Get-Item -LiteralPath $pending).Length) {
                throw "Could not extract $Entry from $Archive."
            }
        } finally {
            $process.Dispose()
        }
        Move-Item -LiteralPath $pending -Destination $Destination -Force
    } finally {
        if (Test-Path -LiteralPath $pending) { Remove-Item -LiteralPath $pending }
    }
    return $Destination
}

function Export-NpmEntry($Archive, $Entry, $Destination) {
    Export-ArchiveEntry $Archive "package/$Entry" $Destination
}

function Get-NpmNoticeFiles($Archive) {
    $paths = & $tar -tf $Archive
    if ($LASTEXITCODE -ne 0) { throw "Could not list $Archive." }
    $paths | Where-Object { $_ -imatch '^package/(?:licen[cs]e|notice|copying|copyright)[a-z0-9_.-]*$' } |
        ForEach-Object { $_.Substring(8) } | Sort-Object -Unique
}

function Get-ApprovedNoticePaths($Archive, $Notice) {
    $available = @(Get-NpmNoticeFiles $Archive)
    foreach ($filename in @($Notice.files)) {
        if ($filename -cnotin $available) {
            throw "Missing reviewed notice $filename for $($Notice.name)@$($Notice.version)."
        }
        $filename
    }
}

function Get-OfficialMcpSourceBase($Commit) {
    if ($Commit -cnotmatch '^[0-9a-f]{40}$') { throw "Invalid upstream commit $Commit." }
    return "https://raw.githubusercontent.com/GPUtw-ai/GPUtw-Skill/$Commit"
}

function Test-SkillPath($Path) {
    if ($Path -cin 'SKILL.md', 'LICENSE') { return $true }
    $parts = $Path -split '/'
    if ($parts.Count -lt 2 -or $parts[0] -cnotin 'guides', 'references', 'scripts', 'commands') { return $false }
    foreach ($part in $parts[1..($parts.Count - 1)]) {
        if ($part -cnotmatch '^[A-Za-z0-9_-][A-Za-z0-9._-]*$' -or $part.EndsWith('.') -or
            $part.Split('.')[0] -imatch '^(?:con|prn|aux|nul|com\d|lpt\d)$') {
            return $false
        }
    }
    return $true
}

function Get-OfficialSkillFile($Cache, $Commit, $Path, $Hash) {
    if (-not (Test-SkillPath $Path)) { throw "Invalid Skill path $Path." }
    $segments = $Path.Split('/')
    $directory = Join-Path $Cache "skill-$Commit"
    if ($segments.Count -gt 1) { $directory = Join-Path $directory ($segments[0..($segments.Count - 2)] -join '/') }
    Get-OfficialAsset $directory "$(Get-OfficialMcpSourceBase $Commit)/$Path" $segments[-1] $Hash
}

function Read-UpstreamPins($Path) {
    $upstream = Get-Content -Raw -LiteralPath $Path | ConvertFrom-Json -AsHashtable
    foreach ($hash in $upstream.bundleSha256, $upstream.licenseSha256, $upstream.node.sha256, $upstream.node.licenseSha256) {
        if ($hash -notmatch '^[0-9a-f]{64}$') { throw 'upstream.json must include each required SHA-256 pin.' }
    }
    if ($upstream.node.version -cnotmatch '^\d+\.\d+\.\d+$') {
        throw "Invalid pinned Node.js version $($upstream.node.version)."
    }
    $skill = $upstream.skill
    if (-not $skill -or $skill.commit -cne $upstream.repoCommit -or $skill.version -cne $upstream.repoTag.Substring(1) -or
        -not @($skill.files | Where-Object { $_.path -ceq 'SKILL.md' }).Count) {
        throw 'upstream.json must pin the Skill files of the bundled GPUtw release. Run update-upstream.ps1.'
    }
    foreach ($file in $skill.files) {
        if (-not (Test-SkillPath $file.path) -or $file.sha256 -notmatch '^[0-9a-f]{64}$') {
            throw "Invalid Skill pin $($file.path) in upstream.json."
        }
    }
    return $upstream
}

# The files that every package has, from their path in the package to their verified source.
function Get-CommonPackageFiles($Repo, $Cache, $Upstream) {
    $mcpVersion = $Upstream.mcpVersion
    $nodeVersion = $Upstream.node.version
    $gputwTarball = Get-OfficialNpmTarball $Cache '@gputw/mcp-server' $mcpVersion $Upstream.npmIntegrity
    $server = Export-NpmEntry $gputwTarball 'dist/stdio.mjs' (Join-Path $Cache "gputw-$mcpVersion-stdio.mjs")
    if (-not (Test-AssetHash $server $Upstream.bundleSha256)) {
        throw 'Official GPUtw bundle SHA-256 did not match.'
    }
    $nodeLicense = Get-OfficialAsset $Cache "https://raw.githubusercontent.com/nodejs/node/v$nodeVersion/LICENSE" 'LICENSE' $Upstream.node.licenseSha256
    $gputwLicense = Get-OfficialAsset $Cache "$(Get-OfficialMcpSourceBase $Upstream.gitHead)/LICENSE" 'GPUtw-LICENSE' $Upstream.licenseSha256

    $files = [ordered]@{
        'runtime/stdio.mjs' = $server
        "licenses/Node.js-$nodeVersion-LICENSE" = $nodeLicense
        "licenses/GPUtw-MCP-$mcpVersion-LICENSE" = $gputwLicense
    }
    foreach ($relative in 'README.md', 'README.zh-TW.md', 'README.ja.md', 'README.ko.md', 'LICENSE', 'upstream.json', 'assets/banner.png') {
        $files[$relative] = Join-Path $Repo $relative
    }
    foreach ($notice in $Upstream.bundledNotices) {
        $archive = Get-OfficialNpmTarball $Cache $notice.name $notice.version $notice.integrity
        $identifier = "$($notice.name.TrimStart('@').Replace('/', '-'))-$($notice.version)"
        foreach ($filename in @(Get-ApprovedNoticePaths $archive $notice)) {
            $filenameInPackage = "$identifier-$filename"
            $files["licenses/npm/$filenameInPackage"] =
                Export-NpmEntry $archive $filename (Join-Path $Cache $filenameInPackage)
        }
    }
    foreach ($file in $Upstream.skill.files) {
        $files["skill/$($file.path)"] = Get-OfficialSkillFile $Cache $Upstream.skill.commit $file.path $file.sha256
    }
    return $files
}

# License files of the crates for $Target, C libraries inside them included, and of the Rust
# standard library. -BuiltOnly leaves out crates that only an unused option of another crate
# would add, such as OpenSSL.
function Get-RustLicenseFiles($Manifest, $Target, [switch]$BuiltOnly) {
    $files = [ordered]@{}
    $metadata = & cargo metadata --locked --offline --filter-platform $Target --format-version 1 --manifest-path $Manifest
    if ($LASTEXITCODE -ne 0) { throw 'Could not read Rust dependency licenses.' }
    if ($BuiltOnly) {
        $built = & cargo tree --locked --offline --target $Target --prefix none --format '{p}' --manifest-path $Manifest |
            ForEach-Object { ($_ -split ' ')[0..1] -join ' ' }
        if ($LASTEXITCODE -ne 0) { throw 'Could not list the Rust dependencies.' }
    }
    foreach ($dependency in ($metadata | ConvertFrom-Json).packages) {
        if (-not $dependency.source) { continue }
        if ($BuiltOnly -and "$($dependency.name) v$($dependency.version)" -cnotin $built) { continue }
        $directory = Split-Path -Parent $dependency.manifest_path
        $licenses = @(Get-ChildItem -LiteralPath $directory -File | Where-Object { $_.Name -match '^(LICENSE|COPYING|NOTICE)' })
        if (-not $licenses) { throw "Missing license for crate $($dependency.name)." }
        $licenses += Get-ChildItem -LiteralPath $directory -Directory | Get-ChildItem -Recurse -File | Where-Object {
            $_.Name -match '^(LICENSE|COPYING|NOTICE)' -and $_.Extension -notin '.rs', '.c', '.h'
        }
        foreach ($license in $licenses) {
            $relative = [IO.Path]::GetRelativePath($directory, $license.FullName).Replace('\', '/')
            $files["licenses/rust/$($dependency.name)-$($dependency.version)/$relative"] = $license.FullName
        }
    }
    $rustRoot = & rustc --print sysroot
    if ($LASTEXITCODE -ne 0) { throw 'Could not locate the Rust standard library notices.' }
    $rustDocs = Join-Path $rustRoot 'share/doc/rust'
    $rustNotice = Join-Path $rustDocs 'COPYRIGHT-library.html'
    if (Test-Path -LiteralPath $rustNotice -PathType Leaf) {
        $files['licenses/rust-standard-library/COPYRIGHT-library.html'] = $rustNotice
        foreach ($license in Get-ChildItem -LiteralPath (Join-Path $rustDocs 'licenses') -File) {
            $files["licenses/rust-standard-library/licenses/$($license.Name)"] = $license.FullName
        }
    }
    return $files
}
