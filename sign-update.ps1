# Signs the update information of a release, or creates a signing key (docs/releasing.md).
# Private keys stay encrypted and outside this repository. Only public keys are committed.
[CmdletBinding(DefaultParameterSetName = 'Sign')]
param(
    # An encrypted private key made with -NewKey.
    [Parameter(Mandatory, ParameterSetName = 'Sign')]
    [string]$PrivateKey,
    [Parameter(ParameterSetName = 'Sign')]
    [string]$Installer = 'dist/GPUtw-MCP-windows-x64-setup.exe',
    # The public keys the launcher trusts.
    [Parameter(ParameterSetName = 'Sign')]
    [string]$PublicKeys = 'update-keys.json',

    # Creates a key pair: writes the encrypted private key here and prints the public key.
    [Parameter(Mandatory, ParameterSetName = 'NewKey')]
    [string]$NewKey,

    # Prints the public key of an encrypted private key again.
    [Parameter(Mandatory, ParameterSetName = 'ShowPublicKey')]
    [string]$ShowPublicKey,

    # Asked for when left out. Never put it on the command line as text.
    [securestring]$Passphrase
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$repo = $PSScriptRoot
$installerName = 'GPUtw-MCP-windows-x64-setup.exe'
$minimumPassphrase = 12

function Read-Passphrase($Prompt) {
    [Net.NetworkCredential]::new('', (Read-Host $Prompt -AsSecureString)).Password
}

function Get-PublicKeyText($Key) {
    $point = $Key.ExportParameters($false).Q
    [Convert]::ToHexString([byte[]]($point.X + $point.Y)).ToLowerInvariant()
}

function New-SigningKey($Path) {
    $target = [IO.Path]::GetFullPath($Path, (Get-Location).ProviderPath)
    # `.git` is a folder in a checkout and a file in a worktree.
    for ($folder = Split-Path -Parent $target; $folder; $folder = Split-Path -Parent $folder) {
        if (Test-Path -LiteralPath (Join-Path $folder '.git')) {
            throw "Keep private keys outside Git repositories ($folder)."
        }
    }
    if (Test-Path -LiteralPath $target) { throw "$target already exists. Keys are never overwritten." }
    if ($Passphrase) {
        $secret = [Net.NetworkCredential]::new('', $Passphrase).Password
    } else {
        $secret = Read-Passphrase 'New passphrase'
        if ($secret -cne (Read-Passphrase 'Repeat the passphrase')) { throw 'The passphrases differ.' }
    }
    if ($secret.Length -lt $minimumPassphrase) {
        throw "Use a passphrase of at least $minimumPassphrase characters."
    }
    $key = [Security.Cryptography.ECDsa]::Create([Security.Cryptography.ECCurve]::CreateFromFriendlyName('nistP256'))
    try {
        $protection = [Security.Cryptography.PbeParameters]::new('Aes256Cbc', 'SHA256', 600000)
        $pem = $key.ExportEncryptedPkcs8PrivateKeyPem($secret.ToCharArray(), $protection)
        # CreateNew refuses a file that appeared in the meantime.
        $file = [IO.File]::Open($target, 'CreateNew', 'Write', 'None')
        try { $file.Write([Text.Encoding]::ASCII.GetBytes("$pem`n")) } finally { $file.Dispose() }
        Write-Host "Encrypted private key: $target"
        Write-Host 'Public key:'
        # Plain text, because a table cuts off a key that is wider than the window.
        Get-PublicKeyText $key
    } finally {
        $key.Dispose()
    }
}

function Open-SigningKey($Path) {
    $pem = Get-Content -Raw -LiteralPath $Path
    if ($pem -cnotmatch 'BEGIN ENCRYPTED PRIVATE KEY') { throw "$Path is not an encrypted private key." }
    $secret = $Passphrase ? [Net.NetworkCredential]::new('', $Passphrase).Password : (Read-Passphrase 'Passphrase')
    $key = [Security.Cryptography.ECDsa]::Create()
    try { $key.ImportFromEncryptedPem($pem, $secret.ToCharArray()) }
    catch {
        $key.Dispose()
        throw "Could not open $Path. Check the passphrase."
    }
    return $key
}

function Show-PublicKey($Path) {
    $key = Open-SigningKey $Path
    try { Get-PublicKeyText $key } finally { $key.Dispose() }
}

function Get-InstallerVersion($File) {
    if ((Split-Path -Leaf $File) -cne $installerName) { throw "The installer must be named $installerName." }
    if (-not (Test-Path -LiteralPath $File -PathType Leaf)) {
        throw "Missing $File. Run package-installer.ps1 first."
    }
    $source = [regex]::Match((Get-Content -Raw -LiteralPath (Join-Path $repo 'tray/Cargo.toml')), '(?m)^version = "(\d+\.\d+\.\d+)"').Groups[1].Value
    $info = (Get-Item -LiteralPath $File).VersionInfo
    # Installers for test groups carry the group in their product name.
    if ("$($info.ProductName)".Trim() -cne 'GPUtw MCP for Windows') { throw "$File is not a release installer." }
    $version = "$($info.ProductVersion)".Trim()
    if (-not $source -or $version -cne $source) {
        throw "$File has version '$version', but this source has '$source'."
    }
    return $version
}

function Write-SignedUpdate {
    $file = [IO.Path]::GetFullPath($Installer, $repo)
    $output = Join-Path (Split-Path -Parent $file) 'gputw-mcp-update.json'
    # After a failure, no files of an earlier run may look like the result of this one.
    foreach ($old in $output, "$output.sig") {
        if (Test-Path -LiteralPath $old) { Remove-Item -LiteralPath $old }
    }
    $version = Get-InstallerVersion $file
    $trusted = Get-Content -Raw -LiteralPath ([IO.Path]::GetFullPath($PublicKeys, $repo)) | ConvertFrom-Json
    $manifest = [ordered]@{
        schema    = 1
        product   = 'gputw-mcp-windows'
        version   = $version
        installer = [ordered]@{
            name   = $installerName
            size   = (Get-Item -LiteralPath $file).Length
            sha256 = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant()
        }
    }
    $bytes = [Text.UTF8Encoding]::new($false).GetBytes(($manifest | ConvertTo-Json).Replace("`r`n", "`n") + "`n")

    $key = Open-SigningKey $PrivateKey
    try {
        $public = Get-PublicKeyText $key
        $role = 'primary', 'backup' | Where-Object { $trusted.$_ -ceq $public } | Select-Object -First 1
        if (-not $role) { throw "The launcher does not trust this key. Its public key is $public." }
        $signature = $key.SignData($bytes, 'SHA256')
    } finally {
        $key.Dispose()
    }

    # Check with the committed public key alone, as the launcher will.
    $point = [Convert]::FromHexString($trusted.$role)
    $parameters = [Security.Cryptography.ECParameters]@{
        Curve = [Security.Cryptography.ECCurve]::CreateFromFriendlyName('nistP256')
        Q     = [Security.Cryptography.ECPoint]@{ X = $point[0..31]; Y = $point[32..63] }
    }
    $check = [Security.Cryptography.ECDsa]::Create($parameters)
    try {
        if ($signature.Length -ne 64 -or -not $check.VerifyData($bytes, $signature, 'SHA256')) {
            throw 'The new signature does not verify.'
        }
    } finally {
        $check.Dispose()
    }

    [IO.File]::WriteAllBytes($output, $bytes)
    [IO.File]::WriteAllText("$output.sig", [Convert]::ToHexString($signature).ToLowerInvariant() + "`n")
    [pscustomobject]@{ Version = $version; Key = $role; Manifest = $output; Signature = "$output.sig" }
}

switch ($PSCmdlet.ParameterSetName) {
    'NewKey' { New-SigningKey $NewKey }
    'ShowPublicKey' { Show-PublicKey $ShowPublicKey }
    default { Write-SignedUpdate }
}
