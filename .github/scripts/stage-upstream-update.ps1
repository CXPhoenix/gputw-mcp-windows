[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [string]$BodyPath
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$repo = Join-Path $PSScriptRoot '../..'
$manifestPath = Join-Path $repo 'upstream.json'
$pins = Get-Content -Raw -LiteralPath $manifestPath | ConvertFrom-Json -AsHashtable
$stableVersion = '^(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)$'
$stableTag = '^v' + $stableVersion.Substring(1)
$repoTag = $pins.repoTag
$mcpVersion = $pins.mcpVersion
if ($repoTag -cnotmatch $stableTag -or $mcpVersion -cnotmatch $stableVersion) {
    throw 'upstream.json must pin a stable GPUtw Git tag and npm MCP version.'
}

$githubAuth = @{}
if ($env:GITHUB_TOKEN) {
    $githubAuth = @{ Authentication = 'Bearer'; Token = ConvertTo-SecureString $env:GITHUB_TOKEN -AsPlainText -Force }
}
$latestRelease = Invoke-RestMethod @githubAuth -Uri 'https://api.github.com/repos/GPUtw-ai/GPUtw-Skill/releases/latest' -UserAgent 'GPUtw-MCP-Windows-Upstream-Check' -TimeoutSec 30
$latestMcp = Invoke-RestMethod -Uri 'https://registry.npmjs.org/@gputw%2fmcp-server/latest' -TimeoutSec 30
if ($latestMcp.name -cne '@gputw/mcp-server') {
    throw 'The npm registry returned an unexpected package name.'
}

$latestTag = $latestRelease.tag_name
if (-not $latestRelease.draft -and -not $latestRelease.prerelease -and
    $latestTag -cmatch $stableTag -and [version]$latestTag.Substring(1) -gt [version]$repoTag.Substring(1)) {
    $repoTag = $latestTag
}
if ($latestMcp.version -cmatch $stableVersion -and [version]$latestMcp.version -gt [version]$mcpVersion) {
    $mcpVersion = $latestMcp.version
}
Write-Host "GPUtw GitHub release $($pins.repoTag) (upstream $latestTag)"
Write-Host "GPUtw npm MCP $($pins.mcpVersion) (upstream $($latestMcp.version))"

$repoChanged = $repoTag -cne $pins.repoTag
$mcpChanged = $mcpVersion -cne $pins.mcpVersion
if ($repoChanged -or $mcpChanged) {
    $updater = Join-Path $repo 'update-upstream.ps1'
    $candidatePath = & $updater -RepoTag $repoTag -McpVersion $mcpVersion -PassThru
    $candidate = Get-Content -Raw -LiteralPath $candidatePath | ConvertFrom-Json -AsHashtable

    if (-not $repoChanged) {
        if ($candidate.repoCommit -cne $pins.repoCommit) {
            throw "The existing GPUtw Git tag $repoTag now points to a different commit."
        }
        $candidate.skill = $pins.skill
    }
    if (-not $mcpChanged) {
        foreach ($field in 'gitHead', 'npmIntegrity', 'bundleSha256', 'licenseSha256') {
            if ($candidate[$field] -cne $pins[$field]) {
                throw "The existing GPUtw npm release $mcpVersion changed its $field."
            }
        }
        $candidate.bundledNotices = $pins.bundledNotices
    }
    if (-not $repoChanged -or -not $mcpChanged) {
        $candidate | ConvertTo-Json -Depth 10 | Set-Content -LiteralPath $candidatePath -Encoding utf8NoBOM
    }

    @"
This pull request proposes newer stable GPUtw versions in upstream.json.

| Source | Current | Proposed |
| --- | --- | --- |
| GPUtw GitHub release | $($pins.repoTag) | [$repoTag](https://github.com/GPUtw-ai/GPUtw-Skill/releases/tag/$repoTag) |
| GPUtw npm MCP | $($pins.mcpVersion) | [$mcpVersion](https://www.npmjs.com/package/@gputw/mcp-server/v/$mcpVersion) |

The upstream verifier checked the source commits, npm integrity, bundled license inventory, and Skill file hashes. Please review the pin changes and upstream release notes before merging.
"@ | Set-Content -LiteralPath $BodyPath -Encoding utf8NoBOM

    & $updater -ReviewedManifest $candidatePath
}

if ($env:GITHUB_OUTPUT) {
    $changed = ($repoChanged -or $mcpChanged).ToString().ToLowerInvariant()
    @("changed=$changed", "repo_tag=$repoTag", "mcp_version=$mcpVersion") |
        Add-Content -LiteralPath $env:GITHUB_OUTPUT -Encoding utf8NoBOM
}
