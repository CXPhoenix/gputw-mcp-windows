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

1. Check `cloudflared.json`. Cloudflare supports a version for one year. To raise it, take the version, and the size and SHA-256 (`digest`) of these files, from `gh api repos/cloudflare/cloudflared/releases/latest`:

   | Name in `cloudflared.json` | File |
   | --- | --- |
   | `windows-x64` | `cloudflared-windows-amd64.exe` |
   | `linux-x64` | `cloudflared-linux-amd64` |
   | `linux-arm64` | `cloudflared-linux-arm64` |
   | `macos-x64` | `cloudflared-darwin-amd64.tgz` |
   | `macos-arm64` | `cloudflared-darwin-arm64.tgz` |

   The two macOS files are archives. Download them, check them against their digest, and enter the size and SHA-256 of the `cloudflared` inside as `program`. Compare every hash with the release notes. For the macOS files, the notes list the hash of the program, not of the archive. Then try a temporary URL before the release.

2. Merge the version change, check out that commit and build the package and the installer.

   ```powershell
   .\package-windows.ps1
   .\package-installer.ps1
   ```

3. Sign the update information. This writes `gputw-mcp-update.json` and `gputw-mcp-update.json.sig` next to the installer. Do not rebuild the installer afterwards.

   ```powershell
   .\sign-update.ps1 -PrivateKey "$HOME\gputw-mcp-keys\primary.pem"
   ```

4. Build the Linux and macOS packages from the same commit. The workflow also tests each package on its own system. Use the ID of the run that `gh run list` shows.

   ```powershell
   gh workflow run unix-packages.yml --ref main
   gh run list --workflow unix-packages.yml --limit 1
   gh run watch <run-id> --exit-status
   gh run download <run-id> --dir dist/unix
   Get-ChildItem dist/unix -Recurse -Filter *.tar.gz | Get-FileHash
   ```

   Check that the run used the commit of the release. These packages are not signed and have no in-app update.

5. Create the GitHub release as a **draft**. Upload the ZIP, the installer, both update files and the four `.tar.gz` files, and put the SHA-256 of each `.tar.gz` in the release notes, because the documentation asks users to compare it. Only then publish the release. Launchers can look for a new release at any time and must find every file.

   Publishing creates the tag, which starts the workflow once more. Its packages are not needed: keep the ones you uploaded, because the hashes would differ.

## When the primary key is lost or stolen

1. Sign with the backup key from now on.
2. In `update-keys.json`, move the backup public key to `primary` and add the public key of a new `backup`.
3. If the key was stolen, also ask users to install the new version by hand: older versions still trust the stolen key.

## When the backup key is lost or stolen

Keep signing with the primary key, and replace only `backup` in `update-keys.json` with a new public key. If the backup key was stolen, also ask users to install the new version by hand.
