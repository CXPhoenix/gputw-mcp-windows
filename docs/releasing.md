# Releasing

For the maintainer. [ADR 0006](adr/0006-signed-update-information.md) explains why releases are signed.

## Signing keys

Do this once, before the first release that supports in-app updates. Without keys, the app only links to the download page. You need two keys: a **primary** key for normal releases and a **backup** key for when the primary is lost or stolen.

1. Create each key outside this repository. The script asks for a passphrase of at least 12 characters and writes an encrypted private key.

   ```powershell
   .\sign-update.ps1 -NewKey "$HOME\gputw-mcp-keys\primary.pem"
   .\sign-update.ps1 -NewKey 'E:\gputw-mcp-backup.pem'
   ```

   The folder must exist. Keep the backup key on offline media, apart from the primary key, and use a different passphrase.

2. Put the two printed public keys in `update-keys.json` as `primary` and `backup`, and commit that file. Public keys are not secret. To print one again, run `.\sign-update.ps1 -ShowPublicKey` with the path of its private key.

Never commit a private key, put one in GitHub Secrets, or type a passphrase as part of a command.

## Each release

1. Check `cloudflared.json`. Cloudflare supports a version for one year. To raise it, take version, size and SHA-256 of `cloudflared-windows-amd64.exe` from `gh api repos/cloudflare/cloudflared/releases/latest`, compare the hash with the release notes, and try a temporary URL before the release.

2. Merge the version change, check out that commit and build the package and the installer.

   ```powershell
   .\package-windows.ps1
   .\package-installer.ps1
   ```

3. Sign the update information. This writes `gputw-mcp-update.json` and `gputw-mcp-update.json.sig` next to the installer. Do not rebuild the installer afterwards.

   ```powershell
   .\sign-update.ps1 -PrivateKey "$HOME\gputw-mcp-keys\primary.pem"
   ```

4. Create the GitHub release as a **draft**, upload the ZIP, the installer and both update files, and only then publish it. Launchers can look for a new release at any time and must find every file.

## When the primary key is lost or stolen

1. Sign with the backup key from now on.
2. In `update-keys.json`, move the backup public key to `primary` and add the public key of a new `backup`.
3. If the key was stolen, also ask users to install the new version by hand: older versions still trust the stolen key.

## When the backup key is lost or stolen

Keep signing with the primary key, and replace only `backup` in `update-keys.json` with a new public key. If the backup key was stolen, also ask users to install the new version by hand.
