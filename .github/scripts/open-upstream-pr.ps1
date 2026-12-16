[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [string]$BodyPath
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

$repo = $env:GITHUB_REPOSITORY
$repoTag = $env:UPSTREAM_REPO_TAG
$mcpVersion = $env:UPSTREAM_MCP_VERSION
if ([string]::IsNullOrWhiteSpace($env:GH_TOKEN)) {
    throw 'Set the GPUTW_UPSTREAM_PR_TOKEN Actions secret to publish the validated pull request.'
}
if ($repoTag -cnotmatch '^v[0-9]+\.[0-9]+\.[0-9]+$' -or $mcpVersion -cnotmatch '^[0-9]+\.[0-9]+\.[0-9]+$') {
    throw 'Expected exact stable versions from the staging step.'
}
$branch = "automation/gputw-$repoTag-mcp-$mcpVersion"

$existing = gh pr list --repo $repo --base main --head $branch --state all --json url,state,isCrossRepository |
    ConvertFrom-Json |
    Where-Object { -not $_.isCrossRepository }
if ($existing) {
    Write-Output "An update PR for this version pair already exists ($($existing.state)): $($existing.url)"
    return
}

$changedPaths = @(git diff --name-only HEAD --)
if ($changedPaths.Count -ne 1 -or $changedPaths[0] -cne 'upstream.json') {
    throw 'An upstream update must change only upstream.json.'
}
$body = (Resolve-Path -LiteralPath $BodyPath).Path
$remoteRef = "refs/heads/$branch"
$gitAuth = @('-c', 'credential.helper=', '-c', 'credential.helper=!gh auth git-credential')
$remote = git @gitAuth ls-remote --heads origin $remoteRef
if ($remote) {
    # A prior run may have pushed the branch and failed before creating the PR.
    git @gitAuth fetch --no-tags origin $remoteRef
    $base = git merge-base HEAD FETCH_HEAD
    $branchChanges = @(git diff --name-only $base FETCH_HEAD --)
    $existingManifest = git rev-parse 'FETCH_HEAD:upstream.json'
    $candidateManifest = git hash-object --path=upstream.json upstream.json
    if ($branchChanges.Count -ne 1 -or $branchChanges[0] -cne 'upstream.json' -or
        $existingManifest -ne $candidateManifest) {
        throw "The existing branch $branch has different changes. Review it on GitHub."
    }
}
else {
    git add -- upstream.json
    git -c 'user.name=github-actions[bot]' -c 'user.email=41898282+github-actions[bot]@users.noreply.github.com' commit -m "Update GPUtw upstream to $repoTag and MCP $mcpVersion"
    git @gitAuth push origin "HEAD:$remoteRef"
}

gh pr create --repo $repo --base main --head $branch --title "Update GPUtw upstream to $repoTag and MCP $mcpVersion" --body-file $body
