"""Installs, updates and removes an isolated build of the installer for the current user.

Needs Inno Setup 6, PowerShell 7 and dist/GPUtw-MCP-windows-x64.zip from package-windows.ps1.
"""

import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import tempfile
import unittest
from uuid import uuid4
import zipfile

import test_portable as portable


ROOT = Path(__file__).resolve().parents[1]
ZIP = Path(os.environ.get("GPUTW_MCP_TEST_ZIP", ROOT / "dist/GPUtw-MCP-windows-x64.zip"))
APP_ID = "{8F0B5C1E-6D0B-4C0E-9A53-2B7C4D1E7A46}"
UNINSTALL_KEY = r"Software\Microsoft\Windows\CurrentVersion\Uninstall"


def package_files():
    with zipfile.ZipFile(ZIP) as archive:
        return {
            Path(name).relative_to("GPUtw-MCP"): archive.read(name)
            for name in archive.namelist()
            if not name.endswith("/")
        }


@unittest.skipUnless(os.name == "nt", "This integration test requires Windows.")
@unittest.skipUnless(ZIP.is_file(), f"Package not found at {ZIP}")
class InstallerTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        # Short enough that Inno Setup does not abbreviate the uninstall key.
        cls.instance = f"test-{uuid4().hex[:8]}"
        cls.build = Path(tempfile.mkdtemp(prefix="gputw-mcp-setup-"))
        cls.addClassCleanup(shutil.rmtree, cls.build, ignore_errors=True)
        result = subprocess.run(
            [
                "pwsh", "-NoProfile", "-File", str(ROOT / "package-installer.ps1"),
                "-Zip", str(ZIP), "-OutputDirectory", str(cls.build), "-Instance", cls.instance,
            ],
            capture_output=True,
            text=True,
            encoding="utf-8",
            # PowerShell writes to a pipe in the console code page.
            errors="replace",
            timeout=300,
        )
        if "Inno Setup 6 was not found" in result.stderr:
            raise unittest.SkipTest("Inno Setup 6 is not installed.")
        if result.returncode:
            raise AssertionError(result.stdout + result.stderr)
        cls.setup = cls.build / f"GPUtw-MCP-windows-x64-setup.{cls.instance}.exe"

    def setUp(self):
        self.folder = Path(tempfile.mkdtemp(prefix="gputw-mcp-app-"))
        self.addCleanup(shutil.rmtree, self.folder, ignore_errors=True)
        self.app = self.folder / "GPUtw 測試"
        self.addCleanup(self.remove_installation)

    def install(self, language="en"):
        return subprocess.run(
            [
                str(self.setup), "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART",
                f"/LANG={language}", f"/DIR={self.app}", f"/LOG={self.folder / 'install.log'}",
            ],
            timeout=120,
        ).returncode

    def uninstall(self):
        uninstaller = self.app / "unins000.exe"
        if not uninstaller.is_file():
            return 0
        return subprocess.run(
            [str(uninstaller), "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"], timeout=120
        ).returncode

    def remove_installation(self):
        # The uninstaller deletes itself a moment after it exits, so go by the entry.
        code = self.uninstall() if self.uninstall_entry() else 0
        left = [name for name in (self.uninstall_entry(), *self.shortcuts()) if name]
        if code or left:
            # Without its uninstaller, Windows could no longer remove the entry.
            portable.delete_registry_tree(self.uninstall_key())
            for name in self.shortcuts():
                (self.programs() / name).unlink()
            raise AssertionError(f"Uninstall exited with {code} and left {left} ({self.folder})")

    def uninstall_key(self):
        return f"{UNINSTALL_KEY}\\{APP_ID}.{self.instance}_is1"

    @staticmethod
    def programs():
        return Path(os.environ["APPDATA"], "Microsoft/Windows/Start Menu/Programs")

    def shortcuts(self):
        return [path.name for path in self.programs().glob(f"*{self.instance}.lnk")]

    def uninstall_entry(self):
        import winreg

        try:
            with winreg.OpenKey(winreg.HKEY_CURRENT_USER, self.uninstall_key()) as key:
                return {
                    name: winreg.QueryValueEx(key, name)[0]
                    for name in ("DisplayName", "DisplayVersion", "InstallLocation")
                }
        except FileNotFoundError:
            return None

    def web_environment(self):
        """Web access on this computer only, with an invented key."""
        env = portable.isolated_env(self.instance)
        with socket.socket() as probe:
            probe.bind(("127.0.0.1", 0))
            port = str(probe.getsockname()[1])

        def cli(*arguments, stdin=None):
            subprocess.run(
                [str(self.app / "gputw-mcp-cli.exe"), *arguments],
                env=env, input=stdin, text=True, encoding="utf-8", capture_output=True, check=True, timeout=30,
            )

        def forget():
            for name in ("key/itest", "web/url-secret"):
                portable.delete_credential(self.instance, name)
            data = Path(os.environ["LOCALAPPDATA"], "GPUtw-MCP", self.instance)
            shutil.rmtree(data, ignore_errors=True)

        self.addCleanup(forget)
        secret = f"gputw_live_{uuid4().hex}\n"
        cli("key", "add", "itest", "--stdin", "--no-check", stdin=secret)
        cli("web", "set", "--mode", "local", "--port", port, "--key", "itest")
        return env

    def connect(self, instance):
        session = portable.Session(instance, exe=self.app / "gputw-mcp.exe")
        self.addCleanup(session.cleanup)
        session.initialize()
        return session

    def test_install_update_and_remove(self):
        self.assertEqual(self.install("zhTW"), 0)
        files = package_files()
        for path, content in files.items():
            self.assertEqual((self.app / path).read_bytes(), content, path)
        installed = {p.relative_to(self.app) for p in self.app.rglob("*") if p.is_file()}
        self.assertEqual(
            {path.name for path in installed - files.keys()},
            {"update.lnk", "unins000.exe", "unins000.dat", "unins000.msg"}
            & {p.name for p in installed},
        )
        version = json.loads(
            subprocess.check_output([str(self.app / "gputw-mcp-cli.exe"), "--json", "--version"])
        )["version"]
        entry = self.uninstall_entry()
        self.assertEqual(entry["DisplayVersion"], version)
        self.assertEqual(Path(entry["InstallLocation"]), self.app)
        self.assertEqual(self.shortcuts(), [f"GPUtw MCP 管理.{self.instance}.lnk"])

        stale = [self.app / "licenses/old-LICENSE", self.app / "skill/old/OLD.md"]
        for path in stale:
            path.parent.mkdir(exist_ok=True)
            path.write_text("old", encoding="utf-8")
        self.assertEqual(self.install("en"), 0)
        self.assertEqual(self.shortcuts(), [f"GPUtw MCP Manager.{self.instance}.lnk"])
        self.assertFalse([path for path in stale if path.exists()])
        self.assertTrue((self.app / "skill/SKILL.md").is_file())

        data = Path(os.environ["LOCALAPPDATA"], "GPUtw-MCP", self.instance)
        self.addCleanup(shutil.rmtree, data, ignore_errors=True)
        (data / "cloudflared").mkdir(parents=True)
        (data / "cloudflared/cloudflared-1.2.3.exe").write_bytes(b"program")
        (data / "web-access.json").write_text("{}", encoding="utf-8")

        self.assertEqual(self.uninstall(), 0)
        portable.wait_for(lambda: not self.app.exists(), "the program folder to be removed")
        # Only what the app downloaded goes; settings stay.
        self.assertEqual([path.name for path in data.iterdir()], ["web-access.json"])
        self.assertIsNone(self.uninstall_entry())
        self.assertEqual(self.shortcuts(), [])

    def test_a_first_install_keeps_other_files_in_the_folder(self):
        mine = self.app / "licenses/mine.txt"
        mine.parent.mkdir(parents=True)
        mine.write_text("mine", encoding="utf-8")
        self.assertEqual(self.install(), 0)
        self.assertEqual(self.uninstall(), 0)
        self.assertEqual(mine.read_text(encoding="utf-8"), "mine")

    def test_live_connections_are_stopped(self):
        self.assertEqual(self.install(), 0)
        sessions = [self.connect(self.instance), self.connect(self.instance)]
        self.assertEqual(self.install(), 0)
        for session in sessions:
            session.wait()

        session = self.connect(self.instance)
        web = subprocess.Popen(
            [str(self.app / "gputw-mcp.exe"), "--web"], env=self.web_environment()
        )
        self.addCleanup(web.kill)
        portable.wait_for(
            lambda: any(parent == web.pid for _, parent, _ in portable.process_snapshot()),
            "web access to start its server",
        )
        self.assertEqual(self.uninstall(), 0)
        session.wait()
        self.assertEqual(web.wait(portable.TIMEOUT), 0)
        portable.wait_for(lambda: not self.app.exists(), "the program folder to be removed")

    def test_nothing_changes_when_the_package_stays_in_use(self):
        self.assertEqual(self.install(), 0)
        # Unlike a connection, this ignores the stop request, and it shows no icon to click.
        blocker = subprocess.Popen(
            [str(self.app / "runtime/node.exe"), "-e", "setInterval(() => {}, 1000)"]
        )
        self.addCleanup(blocker.wait)
        self.addCleanup(blocker.kill)
        marker = self.app / "licenses/marker"
        marker.write_text("kept", encoding="utf-8")
        self.assertNotEqual(self.install(), 0)
        self.assertTrue(marker.is_file())
        self.assertNotEqual(self.uninstall(), 0)
        self.assertTrue((self.app / "runtime/stdio.mjs").is_file())
        self.assertIsNotNone(self.uninstall_entry())
        self.assertIsNone(blocker.poll())


if __name__ == "__main__":
    unittest.main()
