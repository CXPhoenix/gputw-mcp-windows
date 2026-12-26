"""Updates an isolated installation from inside the app, end to end.

Needs Inno Setup 6, PowerShell 7, the Rust toolchain, an interactive desktop with Explorer,
and dist/GPUtw-MCP-windows-x64.zip from package-windows.ps1. Windows open for a moment.

The programs are built with the `update-test` feature: they take updates and keys from the
folder `update-test` next to them, and the old one claims to be version 0.0.1.
"""

import ctypes as C
from ctypes import wintypes as W
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time
import unittest
from uuid import uuid4
import zipfile

import test_installer as installer
import test_portable as portable


ROOT = Path(__file__).resolve().parents[1]
ZIP = installer.ZIP
SETUP_NAME = "GPUtw-MCP-windows-x64-setup.exe"
OLD_VERSION = "0.0.1"
PROGRAMS = ("gputw-mcp.exe", "gputw-mcp-cli.exe")

WM_CLOSE, WM_KEYDOWN, WM_COMMAND, TDM_CLICK_BUTTON = 0x0010, 0x0100, 0x0111, 0x0466
VK_RETURN = 0x0D
IDOK, IDCANCEL = 1, 2
# Control IDs in tray/src/gui/manager.rs and update_dialog.rs.
APP_UPDATE, STATUS = 19, 402
FORM, MESSAGE_BOX = "GPUtwMcpForm", "#32770"

SIGN = """
$key = [Security.Cryptography.ECDsa]::Create([Security.Cryptography.ECCurve]::CreateFromFriendlyName('nistP256'))
$point = $key.ExportParameters($false).Q
$bytes = [IO.File]::ReadAllBytes($env:MANIFEST)
$hex = { param($data) [Convert]::ToHexString([byte[]]$data).ToLowerInvariant() }
[IO.File]::WriteAllText("$env:MANIFEST.sig", (& $hex $key.SignData($bytes, 'SHA256')) + "`n")
@{ primary = (& $hex ($point.X + $point.Y)); backup = $null } | ConvertTo-Json | Set-Content $env:KEYS
"""

if os.name == "nt":
    user = portable.user
    user.GetDlgItem.argtypes = (W.HWND, C.c_int)
    user.GetDlgItem.restype = W.HWND
    user.IsWindow.argtypes = user.IsWindowEnabled.argtypes = user.IsWindowVisible.argtypes = (W.HWND,)
    user.SendMessageTimeoutW.argtypes = (
        W.HWND, W.UINT, W.WPARAM, W.LPARAM, W.UINT, W.UINT, C.POINTER(C.c_size_t)
    )


def text_of(window):
    buffer, result = C.create_unicode_buffer(2048), C.c_size_t()
    address = C.cast(buffer, C.c_void_p).value
    user.SendMessageTimeoutW(window, 0x000D, len(buffer), address, 2, 2000, C.byref(result))
    return buffer.value


def outside(*command):
    """Runs a program the way Explorer does, and waits for it.

    The terminal that runs the tests can belong to a packaged app, whose programs write the
    registry where the updater, which Explorer starts, would not see it.
    """
    folder = Path(tempfile.mkdtemp(prefix="gputw-mcp-outside-"))
    try:
        script, done = folder / "run.cmd", folder / "done"
        line = subprocess.list2cmdline([str(part) for part in command]).replace("%", "%%")
        script.write_text(
            f'@chcp 65001 >nul\r\n@{line}\r\n@>"{done}.part" echo %errorlevel%\r\n'
            f'@move "{done}.part" "{done}" >nul\r\n',
            encoding="utf-8",
        )
        subprocess.run(["explorer.exe", str(script)], timeout=30)
        deadline = time.monotonic() + 90
        while not done.is_file():
            if time.monotonic() > deadline:
                raise AssertionError(f"{command[0]} did not finish")
            time.sleep(0.1)
        return int(done.read_text())
    finally:
        shutil.rmtree(folder, ignore_errors=True)


@unittest.skipUnless(os.name == "nt", "This integration test requires Windows.")
@unittest.skipUnless(ZIP.is_file(), f"Package not found at {ZIP}")
class InAppUpdateTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.instance = f"test-{uuid4().hex[:8]}"
        cls.build = Path(tempfile.mkdtemp(prefix="gputw-mcp-update-"))
        cls.addClassCleanup(shutil.rmtree, cls.build, ignore_errors=True)
        cls.old = cls.build_installer("old", OLD_VERSION)
        cls.new = cls.build_installer("new", None)
        cls.version = json.loads(
            subprocess.check_output([str(cls.build / "new" / PROGRAMS[1]), "--json", "--version"])
        )["version"]

    @classmethod
    def build_installer(cls, name, version):
        env = {key: value for key, value in os.environ.items() if key != "GPUTW_TEST_VERSION"}
        if version:
            env["GPUTW_TEST_VERSION"] = version
        target = ROOT / "tray/target/update-test"
        subprocess.run(
            ["cargo", "build", "--quiet", "--locked", "--features", "update-test",
             "--manifest-path", str(ROOT / "tray/Cargo.toml"), "--target-dir", str(target)],
            check=True, env=env, timeout=600,
        )
        folder = cls.build / name
        folder.mkdir()
        for program in PROGRAMS:
            shutil.copy2(target / "debug" / program, folder / program)
        package = folder / "package.zip"
        with zipfile.ZipFile(ZIP) as source, zipfile.ZipFile(package, "w") as output:
            for item in source.namelist():
                program = Path(item).name
                if item == f"GPUtw-MCP/{program}" and program in PROGRAMS:
                    output.write(folder / program, item)
                elif not item.endswith("/"):
                    output.writestr(item, source.read(item))
        command = ["pwsh", "-NoProfile", "-File", str(ROOT / "package-installer.ps1"),
                   "-Zip", str(package), "-OutputDirectory", str(folder)]
        # Such a build must never become a release.
        refused = subprocess.run(command, capture_output=True, text=True, errors="replace")
        if "Inno Setup 6 was not found" in refused.stderr:
            raise unittest.SkipTest("Inno Setup 6 is not installed.")
        assert refused.returncode and not (folder / SETUP_NAME).exists(), refused.stdout
        result = subprocess.run(
            [*command, "-Instance", cls.instance], capture_output=True, text=True, errors="replace"
        )
        assert result.returncode == 0, result.stdout + result.stderr
        return folder / f"GPUtw-MCP-windows-x64-setup.{cls.instance}.exe"

    def setUp(self):
        self.folder = Path(tempfile.mkdtemp(prefix="gputw-mcp-app-"))
        self.addCleanup(shutil.rmtree, self.folder, ignore_errors=True)
        self.app = self.folder / "GPUtw 測試"
        self.data = Path(os.environ["LOCALAPPDATA"]) / "GPUtw-MCP" / self.instance
        self.updates = self.data / "updates"
        self.addCleanup(shutil.rmtree, self.data, ignore_errors=True)
        self.addCleanup(self.uninstall)
        self.addCleanup(self.close_windows)
        self.assertEqual(outside(self.old, *self.silent(), f"/DIR={self.app}"), 0)
        self.offer(self.new)

    @staticmethod
    def silent():
        return "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"

    def uninstall(self):
        uninstaller = self.app / "unins000.exe"
        if uninstaller.is_file():
            self.assertEqual(outside(uninstaller, *self.silent()), 0)

    def offer(self, setup):
        """Publishes `setup` as the newest release, signed with a new key."""
        source = self.app / "update-test"
        source.mkdir(exist_ok=True)
        shutil.copy2(setup, source / SETUP_NAME)
        content = (source / SETUP_NAME).read_bytes()
        manifest = source / "gputw-mcp-update.json"
        manifest.write_text(json.dumps({
            "schema": 1, "product": "gputw-mcp-windows", "version": self.version,
            "installer": {
                "name": SETUP_NAME, "size": len(content),
                "sha256": hashlib.sha256(content).hexdigest(),
            },
        }), encoding="utf-8")
        subprocess.run(
            ["pwsh", "-NoProfile", "-Command", SIGN], check=True, timeout=60,
            env={**os.environ, "MANIFEST": str(manifest), "KEYS": str(source / "keys.json")},
        )
        (source / "latest.txt").write_text(self.version, encoding="ascii")

    # ------------------------------------------------------------------ windows

    def managers(self):
        return portable.find_windows(f"GPUtwMcpManager.{self.instance}")

    def owned(self, class_name, pids):
        return next((w for w in portable.find_windows(class_name)
                     if portable.window_owner(w) in pids and user.IsWindowVisible(w)), None)

    def launcher_pids(self):
        """Processes of this installation. Their names alone could match the user's own."""
        query = ("Get-CimInstance Win32_Process -Filter \"Name='gputw-mcp.exe'\" | "
                 "ForEach-Object { \"$($_.ProcessId)|$($_.ExecutablePath)\" }")
        output = subprocess.check_output(
            ["pwsh", "-NoProfile", "-Command",
             f"[Console]::OutputEncoding = [Text.Encoding]::UTF8; {query}"],
            encoding="utf-8",
        )
        rows = (line.split("|", 1) for line in output.splitlines() if "|" in line)
        return {int(pid) for pid, path in rows
                if path and os.path.normcase(path) == os.path.normcase(self.app / PROGRAMS[0])}

    def setup_pids(self):
        return {pid for pid, _, name in portable.process_snapshot()
                if name.startswith("GPUtw-MCP-update-")}

    def close_windows(self):
        for box in [w for w in portable.find_windows(MESSAGE_BOX)
                    if portable.window_owner(w) in self.setup_pids() | self.launcher_pids()]:
            self.dismiss(box)
        for form in [w for w in portable.find_windows(FORM)
                     if portable.window_owner(w) in self.launcher_pids()]:
            user.PostMessageW(form, WM_COMMAND, IDCANCEL, 0)
        time.sleep(0.5)
        for window in self.managers():
            user.PostMessageW(window, WM_CLOSE, 0, 0)
        portable.wait_for(lambda: not self.managers(), "the manager to close")
        portable.wait_for(lambda: not self.setup_pids(), "Setup to end")

    @staticmethod
    def accept(box):
        """Presses OK in a question. Task dialogs and message boxes take different messages."""
        user.PostMessageW(box, TDM_CLICK_BUTTON, IDOK, 0)
        user.PostMessageW(box, WM_COMMAND, IDOK, 0)

    @staticmethod
    def dismiss(box):
        """Closes a message, or answers a question with Cancel."""
        user.PostMessageW(box, WM_CLOSE, 0, 0)

    def open_manager(self, *arguments):
        subprocess.Popen(
            [str(self.app / PROGRAMS[0]), *arguments], env=portable.isolated_env(self.instance)
        )

    def open_update_dialog(self):
        """Starts at the button in the manager, which hands over to a window from Explorer."""
        self.open_manager()
        first = portable.wait_for(self.managers, "the manager")[0]
        first_pid = portable.window_owner(first)
        button = user.GetDlgItem(first, APP_UPDATE)
        portable.wait_for(lambda: user.IsWindowVisible(button), "the update banner")
        user.PostMessageW(first, WM_COMMAND, APP_UPDATE, 0)

        def replaced():
            # A window that is just closing has the owner 0.
            return next(
                (w for w in self.managers() if portable.window_owner(w) not in (0, first_pid)), None
            )

        self.manager = portable.wait_for(replaced, "the manager started by Explorer")
        pid = portable.window_owner(self.manager)
        processes = {process: (parent, name) for process, parent, name in portable.process_snapshot()}
        self.assertEqual(processes[processes[pid][0]][1].lower(), "explorer.exe")
        portable.wait_for(lambda: OLD_VERSION in text_of(self.manager), "its title")
        self.dialog = portable.wait_for(lambda: self.owned(FORM, {pid}), "the update dialog")
        update = user.GetDlgItem(self.dialog, IDOK)
        portable.wait_for(lambda: user.IsWindowEnabled(update), "the update to be found")

    def status(self):
        return text_of(user.GetDlgItem(self.dialog, STATUS))

    def leftovers(self):
        return [path.name for path in self.updates.glob("*") if path.suffix in (".exe", ".part")]

    def assert_unchanged(self):
        for program in PROGRAMS:
            self.assertEqual(
                (self.app / program).read_bytes(), (self.build / "old" / program).read_bytes()
            )

    # ------------------------------------------------------------------ tests

    def test_update_with_a_live_connection(self):
        session = portable.Session(self.instance, exe=self.app / PROGRAMS[0])
        self.addCleanup(session.cleanup)
        session.initialize()
        self.open_update_dialog()
        user.PostMessageW(self.dialog, WM_COMMAND, IDOK, 0)

        # Setup asks before it stops the connection.
        question = portable.wait_for(
            lambda: self.owned(MESSAGE_BOX, self.setup_pids()), "the question about connections"
        )
        self.assertIsNone(session.process.poll())
        # Opening the manager now must neither report a failure nor keep the file in use.
        self.open_manager()
        portable.wait_for(
            lambda: self.owned(FORM, self.launcher_pids()), "the notice about the update"
        )
        self.assertFalse(self.managers())
        # The notice stays open here, and closes by itself in time for Setup.
        self.accept(question)
        session.wait()

        def updated():
            return next((w for w in self.managers() if self.version in text_of(w)), None)

        manager = portable.wait_for(updated, "the updated manager")
        pid = portable.window_owner(manager)
        done = portable.wait_for(lambda: self.owned(MESSAGE_BOX, {pid}), "the result")
        for program in PROGRAMS:
            self.assertEqual(
                (self.app / program).read_bytes(), (self.build / "new" / program).read_bytes()
            )
        self.assertFalse((self.updates / "update-state.json").exists())
        self.assertTrue((self.updates / "install.log").is_file())
        self.dismiss(done)
        self.close_windows()

        # The next manager deletes the installer, and has nothing to report or offer.
        self.open_manager()
        manager = portable.wait_for(self.managers, "the manager")[0]
        portable.wait_for(lambda: not self.leftovers(), "the installer to be deleted")
        time.sleep(3)
        self.assertFalse(user.IsWindowVisible(user.GetDlgItem(manager, APP_UPDATE)))
        self.assertIsNone(self.owned(MESSAGE_BOX, {portable.window_owner(manager)}))

    def test_changed_or_cancelled_downloads_install_nothing(self):
        source = self.app / "update-test"
        content = bytearray((source / SETUP_NAME).read_bytes())
        content[len(content) // 2] ^= 1
        (source / SETUP_NAME).write_bytes(content)
        self.open_update_dialog()
        found = self.status()
        user.PostMessageW(self.dialog, WM_COMMAND, IDOK, 0)
        portable.wait_for(
            lambda: "the file is not the expected one" in self.status(), "the refusal"
        )
        self.assertNotIn("not the expected one", found)
        self.assertEqual(self.leftovers(), [])
        self.assertFalse(self.setup_pids())

        # Enter stands for Cancel until the user moves to the button, so a key pressed while
        # the dialog was looking for the update cannot approve it.
        first = self.dialog
        cancel = user.GetDlgItem(first, IDCANCEL)
        user.PostMessageW(cancel, WM_KEYDOWN, VK_RETURN, 0)
        portable.wait_for(lambda: not user.IsWindow(first), "Enter to close the dialog")
        self.assertEqual(self.leftovers(), [])
        self.close_windows()
        self.open_update_dialog()

        # The same dialog can try again. This time the user cancels.
        (source / "slow").touch()
        update = user.GetDlgItem(self.dialog, IDOK)
        portable.wait_for(lambda: user.IsWindowEnabled(update), "the button")
        user.PostMessageW(self.dialog, WM_COMMAND, IDOK, 0)
        portable.wait_for(self.leftovers, "the download to start")
        self.assertTrue(all(name.endswith(".part") for name in self.leftovers()))
        user.PostMessageW(self.dialog, WM_COMMAND, IDCANCEL, 0)
        portable.wait_for(lambda: not self.leftovers(), "the partial file to be deleted")
        self.assertFalse(self.setup_pids())
        self.assertTrue(self.managers())
        self.assert_unchanged()

    def test_a_failed_installation_is_reported_once(self):
        blocker = subprocess.Popen(
            [str(self.app / "runtime/node.exe"), "-e", "setInterval(() => {}, 1000)"]
        )
        self.addCleanup(blocker.wait)
        self.addCleanup(blocker.kill)
        self.open_update_dialog()
        user.PostMessageW(self.dialog, WM_COMMAND, IDOK, 0)
        question = portable.wait_for(
            lambda: self.owned(MESSAGE_BOX, self.setup_pids()), "the question"
        )
        self.accept(question)

        def failure():
            box = self.owned(MESSAGE_BOX, self.setup_pids())
            return box if box != question else None

        # Setup keeps trying for ten seconds.
        time.sleep(8)
        self.dismiss(portable.wait_for(failure, "the error from Setup"))
        portable.wait_for(lambda: not self.setup_pids(), "Setup to end")
        self.assert_unchanged()

        for reported in (True, False):
            self.open_manager()
            manager = portable.wait_for(self.managers, "the manager")[0]
            pid = {portable.window_owner(manager)}
            if reported:
                box = portable.wait_for(lambda: self.owned(MESSAGE_BOX, pid), "the report")
                self.dismiss(box)
            else:
                time.sleep(1)
                self.assertIsNone(self.owned(MESSAGE_BOX, pid))
            self.close_windows()

    def test_a_copy_that_was_not_installed_only_links_to_the_download(self):
        def button_text():
            self.open_manager()
            manager = portable.wait_for(self.managers, "the manager")[0]
            button = user.GetDlgItem(manager, APP_UPDATE)
            portable.wait_for(lambda: user.IsWindowVisible(button), "the banner")
            text = text_of(button)
            self.close_windows()
            return text

        installed = button_text()
        original = self.app
        copy = self.folder / "copy"
        shutil.copytree(original, copy)
        self.app = copy
        try:
            self.assertNotEqual(button_text(), installed)
        finally:
            self.app = original


if __name__ == "__main__":
    unittest.main()
