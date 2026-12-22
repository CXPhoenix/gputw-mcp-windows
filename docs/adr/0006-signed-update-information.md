# In-app updates trust an offline signing key, not GitHub

GPUtw MCP Manager will be able to download and start the installer of a newer version. The installer is not code-signed, and files the launcher downloads itself normally carry no Mark of the Web, so SmartScreen does not usually check them. The launcher's own check is therefore the only one.

Each release carries `gputw-mcp-update.json`, with the version and the installer's size and SHA-256, and an ECDSA P-256 signature over its exact bytes. The launcher embeds two public keys from `update-keys.json`, a primary and a backup. It checks the signature before it reads the file, and accepts only a version that matches the release and is newer than itself. The private keys are kept offline by the maintainer, encrypted, and never in this repository, GitHub Secrets or CI.

If the primary key is lost or stolen, the backup key becomes the primary and signs every later release, and a new backup is added. Launchers that skipped a version can then still verify the newest one. After a theft, users must also be told to update by hand, because older versions still trust the stolen key. If only the backup key is affected, the primary keeps signing and the backup is replaced.

## Considered Options

- **HTTPS and the SHA-256 that GitHub reports**: no keys to manage, but whoever takes over the publishing account replaces the installer and its hash together.
- **Signing in CI**: more convenient, but the key would then be only as safe as the GitHub account.
- **Authenticode**: also helps with SmartScreen, but needs a certificate and identity checks. It can be added later.
- **Ed25519 (minisign)**: a common choice, but Windows CNG does not offer it on every supported version, so it would need another crate.

## Consequences

Releases need a signing step on the maintainer's computer; see [Releasing](../releasing.md). Losing both keys ends in-app updates for existing installations, which must then be updated by hand.

Someone who takes over the publishing account can still hide an update, or offer an older signed version that is newer than the installed one. Preventing that needs signatures that expire and regular re-signing, so it is accepted here.

The first version with public keys must still be installed by hand.
