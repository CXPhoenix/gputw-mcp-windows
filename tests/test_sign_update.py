"""Checks sign-update.ps1 with throwaway keys. Needs PowerShell 7.

Signing also needs dist/GPUtw-MCP-windows-x64-setup.exe from package-installer.ps1.
"""

import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[1]
SETUP = ROOT / "dist/GPUtw-MCP-windows-x64-setup.exe"
PASSPHRASE = "throwaway test passphrase"


def sign_update(*arguments, passphrase=PASSPHRASE):
    """Runs the script the way a maintainer does, but without its passphrase prompt."""
    quoted = " ".join(
        value if value.startswith("-") else "'" + value.replace("'", "''") + "'"
        for value in map(str, arguments)
    )
    script = str(ROOT / "sign-update.ps1").replace("'", "''")
    command = (
        "$ProgressPreference = 'SilentlyContinue'; [Console]::OutputEncoding = [Text.Encoding]::UTF8; "
        "$secret = ConvertTo-SecureString $env:SIGN_TEST_PASSPHRASE -AsPlainText -Force; "
        f"try {{ & '{script}' {quoted} -Passphrase $secret 6>$null | ConvertTo-Json }} "
        "catch { [Console]::Error.WriteLine($_.Exception.Message); exit 1 }"
    )
    return subprocess.run(
        ["pwsh", "-NoProfile", "-Command", command],
        env={**os.environ, "SIGN_TEST_PASSPHRASE": passphrase},
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=120,
    )


@unittest.skipUnless(os.name == "nt", "This integration test requires Windows.")
class SignUpdateTests(unittest.TestCase):
    def setUp(self):
        self.folder = Path(tempfile.mkdtemp(prefix="gputw-mcp-sign-"))
        self.addCleanup(shutil.rmtree, self.folder, ignore_errors=True)

    def refused(self, message, *arguments, **options):
        result = sign_update(*arguments, **options)
        self.assertEqual(result.returncode, 1, result.stdout)
        self.assertIn(message, result.stderr)

    def new_key(self, name="key.pem"):
        result = sign_update("-NewKey", self.folder / name)
        self.assertEqual(result.returncode, 0, result.stderr)
        return self.folder / name, json.loads(result.stdout)

    def trust(self, primary, backup=None):
        path = self.folder / "keys.json"
        path.write_text(json.dumps({"primary": primary, "backup": backup}), encoding="utf-8")
        return path

    def test_private_keys_are_encrypted_and_never_overwritten(self):
        key, public = self.new_key()
        self.assertRegex(public, "^[0-9a-f]{128}$")
        content = key.read_text(encoding="ascii")
        self.assertTrue(content.startswith("-----BEGIN ENCRYPTED PRIVATE KEY-----"))
        shown = sign_update("-ShowPublicKey", key)
        self.assertEqual(shown.returncode, 0, shown.stderr)
        self.assertEqual(json.loads(shown.stdout), public)
        self.refused("Check the passphrase", "-ShowPublicKey", key, passphrase="another passphrase")
        self.refused("already exists", "-NewKey", key)
        self.assertEqual(key.read_text(encoding="ascii"), content)
        self.refused("outside Git repositories", "-NewKey", ROOT / "dist" / "key.pem")
        (self.folder / "checkout/.git").mkdir(parents=True)
        self.refused("outside Git repositories", "-NewKey", self.folder / "checkout/key.pem")
        self.refused("at least 12", "-NewKey", self.folder / "weak.pem", passphrase="short")
        self.assertFalse((self.folder / "weak.pem").exists())

    @unittest.skipUnless(SETUP.is_file(), f"Installer not found at {SETUP}")
    def test_signing_describes_the_installer(self):
        setup = self.folder / SETUP.name
        shutil.copy2(SETUP, setup)
        key, public = self.new_key()
        manifest = self.folder / "gputw-mcp-update.json"

        def arguments(*trusted):
            return ("-PrivateKey", key, "-Installer", setup, "-PublicKeys", self.trust(*trusted))

        for role, keys in (("primary", (public, None)), ("backup", ("0" * 128, public))):
            result = sign_update(*arguments(*keys))
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(json.loads(result.stdout)["Key"], role)
        content = manifest.read_bytes()
        self.assertNotIn(b"\r", content)
        installer = json.loads(content)["installer"]
        self.assertEqual(installer["name"], SETUP.name)
        self.assertEqual(installer["size"], setup.stat().st_size)
        self.assertEqual(installer["sha256"], hashlib.sha256(setup.read_bytes()).hexdigest())
        signature = manifest.with_name(manifest.name + ".sig")
        self.assertRegex(signature.read_text(encoding="ascii"), "^[0-9a-f]{128}\n$")

        # A failed run also removes the files of the run before it.
        self.refused("does not trust this key", *arguments("0" * 128))
        self.assertFalse(manifest.exists() or signature.exists())
        self.refused("Check the passphrase", *arguments(public), passphrase="another passphrase")
        renamed = setup.rename(self.folder / "GPUtw-MCP-windows-x64-setup.test.exe")
        self.refused("must be named", "-PrivateKey", key, "-Installer", renamed)
        self.assertFalse(manifest.exists() or signature.exists())


if __name__ == "__main__":
    unittest.main()
