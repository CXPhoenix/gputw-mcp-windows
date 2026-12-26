"""Run with Python 3.10+ inside a Windows session that has an Explorer taskbar."""

import ctypes as C
from ctypes import wintypes as W
from contextlib import ExitStack
import json
import os
import re
import shutil
from pathlib import Path
from queue import Empty, Queue
import socket
import subprocess
import tempfile
import threading
import time
import unittest
from http.client import HTTPConnection
from uuid import uuid4


ROOT = Path(__file__).resolve().parents[1]
EXE = Path(os.environ.get("GPUTW_MCP_TEST_EXE", ROOT / "dist/GPUtw-MCP/gputw-mcp.exe"))
TIMEOUT = 12
CLI = EXE.with_name("gputw-mcp-cli.exe")


class NotifyIconIdentifier(C.Structure):
    _fields_ = [
        ("cbSize", W.DWORD),
        ("hWnd", W.HWND),
        ("uID", W.UINT),
        ("guidItem", C.c_ubyte * 16),
    ]


class ProcessEntry(C.Structure):
    _fields_ = [
        ("dwSize", W.DWORD),
        ("cntUsage", W.DWORD),
        ("th32ProcessID", W.DWORD),
        ("th32DefaultHeapID", C.c_size_t),
        ("th32ModuleID", W.DWORD),
        ("cntThreads", W.DWORD),
        ("th32ParentProcessID", W.DWORD),
        ("pcPriClassBase", W.LONG),
        ("dwFlags", W.DWORD),
        ("szExeFile", W.WCHAR * 260),
    ]


if os.name == "nt":
    user = C.WinDLL("user32", use_last_error=True)
    shell = C.WinDLL("shell32", use_last_error=True)
    kernel = C.WinDLL("kernel32", use_last_error=True)
    window_callback = C.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)
    user.EnumWindows.argtypes = (window_callback, W.LPARAM)
    user.EnumWindows.restype = W.BOOL
    user.GetClassNameW.argtypes = (W.HWND, W.LPWSTR, C.c_int)
    user.GetWindowThreadProcessId.argtypes = (W.HWND, C.POINTER(W.DWORD))
    user.GetWindowThreadProcessId.restype = W.DWORD
    user.PostMessageW.argtypes = (W.HWND, W.UINT, W.WPARAM, W.LPARAM)
    user.PostMessageW.restype = W.BOOL
    shell.Shell_NotifyIconGetRect.argtypes = (C.POINTER(NotifyIconIdentifier), C.POINTER(W.RECT))
    shell.Shell_NotifyIconGetRect.restype = W.LONG
    kernel.CreateToolhelp32Snapshot.argtypes = (W.DWORD, W.DWORD)
    kernel.CreateToolhelp32Snapshot.restype = W.HANDLE
    kernel.Process32FirstW.argtypes = kernel.Process32NextW.argtypes = (
        W.HANDLE, C.POINTER(ProcessEntry)
    )
    kernel.Process32FirstW.restype = kernel.Process32NextW.restype = W.BOOL
    kernel.CloseHandle.argtypes = (W.HANDLE,)
    kernel.CloseHandle.restype = W.BOOL


def process_snapshot():
    handle = kernel.CreateToolhelp32Snapshot(0x00000002, 0)
    if handle == C.c_void_p(-1).value:
        raise C.WinError(C.get_last_error())
    try:
        entry = ProcessEntry(dwSize=C.sizeof(ProcessEntry))
        process = kernel.Process32FirstW(handle, C.byref(entry))
        while process:
            yield entry.th32ProcessID, entry.th32ParentProcessID, entry.szExeFile
            process = kernel.Process32NextW(handle, C.byref(entry))
    finally:
        kernel.CloseHandle(handle)


def find_windows(class_name):
    found = []

    @window_callback
    def visit(hwnd, _):
        name = C.create_unicode_buffer(256)
        user.GetClassNameW(hwnd, name, len(name))
        if name.value == class_name:
            found.append(hwnd)
        return True

    if not user.EnumWindows(visit, 0):
        raise C.WinError(C.get_last_error())
    return found


def window_owner(window):
    owner = W.DWORD()
    user.GetWindowThreadProcessId(window, C.byref(owner))
    return owner.value


def icon_registered(window):
    identifier = NotifyIconIdentifier(C.sizeof(NotifyIconIdentifier), window, 1)
    return shell.Shell_NotifyIconGetRect(C.byref(identifier), C.byref(W.RECT())) == 0


def wait_for(condition, description):
    deadline = time.monotonic() + TIMEOUT
    while time.monotonic() < deadline:
        if result := condition():
            return result
        time.sleep(0.05)
    raise AssertionError(f"Timed out waiting for {description}.")


def isolated_env(instance):
    env = {key: value for key, value in os.environ.items() if not key.startswith("GPUTW_")}
    env["GPUTW_MCP_INSTANCE"] = instance
    return env


def run_cli(instance, *arguments, stdin=None):
    # Without piped input, use NUL so the CLI never waits on the test runner's console.
    options = {"input": stdin} if stdin is not None else {"stdin": subprocess.DEVNULL}
    return subprocess.run(
        [str(CLI), "--json", *arguments],
        env=isolated_env(instance),
        capture_output=True,
        text=True,
        encoding="utf-8",
        timeout=30,
        **options,
    )


def delete_credential(instance, name):
    """Removes a secret of a test group from Credential Manager, if it is there."""
    delete = C.WinDLL("advapi32", use_last_error=True).CredDeleteW
    delete.argtypes = (W.LPCWSTR, W.DWORD, W.DWORD)
    if not delete(f"GPUtw MCP.{instance}/{name}", 1, 0) and C.get_last_error() != 1168:
        raise C.WinError(C.get_last_error())


def delete_registry_tree(path):
    import winreg

    try:
        key = winreg.OpenKey(winreg.HKEY_CURRENT_USER, path, 0, winreg.KEY_ALL_ACCESS)
    except FileNotFoundError:
        return
    with key:
        while True:
            try:
                child = winreg.EnumKey(key, 0)
            except OSError:
                break
            delete_registry_tree(f"{path}\\{child}")
    winreg.DeleteKey(winreg.HKEY_CURRENT_USER, path)


class Session:
    def __init__(self, instance, *arguments, exe=EXE):
        self.process = subprocess.Popen(
            [str(exe), "--stdio", *arguments],
            env=isolated_env(instance),
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            encoding="utf-8",
        )
        self.errors = []
        self.messages = Queue()
        self.stdout_reader = threading.Thread(target=self.read_output, daemon=True)
        self.stderr_reader = threading.Thread(target=self.read_errors, daemon=True)
        self.stdout_reader.start()
        self.stderr_reader.start()

    def read_output(self):
        for line in self.process.stdout:
            self.messages.put(line)
        self.messages.put(None)

    def read_errors(self):
        self.errors.extend(self.process.stderr)

    def send(self, **message):
        self.process.stdin.write(json.dumps({"jsonrpc": "2.0", **message}) + "\n")
        self.process.stdin.flush()

    def response(self, request_id):
        try:
            line = self.messages.get(timeout=TIMEOUT)
        except Empty as error:
            raise AssertionError(f"No response for request {request_id}.") from error
        if line is None:
            self.stderr_reader.join(0.5)
            raise AssertionError(
                f"MCP pipe closed before request {request_id} completed. "
                f"stderr: {''.join(self.errors)}"
            )
        message = json.loads(line)
        if message.get("id") != request_id or "result" not in message:
            raise AssertionError(f"Unexpected response for request {request_id}: {message!r}")
        return message["result"]

    def initialize(self):
        self.send(
            id=1,
            method="initialize",
            params={
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": {"name": "portable-lifecycle-test", "version": "1"},
            },
        )
        result = self.response(1)
        self.send(method="notifications/initialized")
        return result

    def list_tools(self):
        self.send(id=2, method="tools/list")
        return self.response(2)["tools"]

    def node_pid(self):
        return wait_for(
            lambda: next(
                (
                    pid
                    for pid, parent, exe in process_snapshot()
                    if parent == self.process.pid and exe.lower() == "node.exe"
                ),
                None,
            ),
            "the official Node.js child process",
        )

    def wait(self):
        code = self.process.wait(TIMEOUT)
        self.stderr_reader.join(1)
        if code != 0:
            raise AssertionError(f"Launcher exited with code {code}: {''.join(self.errors)}")

    def close(self):
        self.process.stdin.close()
        self.wait()

    def cleanup(self):
        if self.process.poll() is None:
            self.process.kill()
        self.process.wait(TIMEOUT)
        self.stdout_reader.join(1)
        self.stderr_reader.join(1)
        for stream in (self.process.stdin, self.process.stdout, self.process.stderr):
            stream.close()


@unittest.skipUnless(os.name == "nt", "This integration test requires Windows.")
class PortableMcpTests(unittest.TestCase):
    def test_stdio_and_tray_share_lifecycle(self):
        self.assertTrue(EXE.is_file(), f"Portable executable not found at {EXE}")
        upstream = json.loads(EXE.with_name("upstream.json").read_text(encoding="utf-8-sig"))
        instance = f"test-{uuid4().hex}"
        class_name = f"GPUtwMcpTrayWindow.{instance}"

        def tray_window():
            windows = find_windows(class_name)
            self.assertLessEqual(len(windows), 1, "Multiple tray windows were opened.")
            return windows[0] if windows and icon_registered(windows[0]) else None

        def exited(node_pid):
            return all(pid != node_pid for pid, _, _ in process_snapshot())

        with ExitStack() as stack:
            def start():
                session = Session(instance)
                stack.callback(session.cleanup)
                self.assertEqual(session.initialize()["serverInfo"]["version"], upstream["mcpVersion"])
                tools = {tool["name"] for tool in session.list_tools()}
                self.assertIn("list-gpus", tools)
                return session

            first = start()
            first_worker = first.node_pid()
            first_window = wait_for(tray_window, "the first registered tray icon")
            self.assertEqual(window_owner(first_window), first.process.pid)

            second = start()
            second_worker = second.node_pid()
            self.assertEqual(tray_window(), first_window)

            first.close()
            wait_for(lambda: exited(first_worker), "the first worker to exit")
            remaining_window = wait_for(tray_window, "the second client's replacement tray icon")
            self.assertEqual(window_owner(remaining_window), second.process.pid)
            self.assertIn("list-gpus", {tool["name"] for tool in second.list_tools()})

            second.close()
            wait_for(lambda: exited(second_worker), "the last worker to exit")
            wait_for(lambda: not find_windows(class_name), "the tray window to close")
            self.assertFalse(icon_registered(remaining_window))

            first = start()
            second = start()
            workers = [first.node_pid(), second.node_pid()]
            closing_window = wait_for(tray_window, "the reopened tray icon")
            if not user.PostMessageW(closing_window, 0x0010, 0, 0):
                raise C.WinError(C.get_last_error())
            for session, worker in zip((first, second), workers):
                session.wait()
                wait_for(lambda: exited(worker), "the worker to exit after closing the tray")
            wait_for(lambda: not find_windows(class_name), "the closed tray to disappear")
            self.assertFalse(icon_registered(closing_window))

            reopened = start()
            wait_for(tray_window, "a new tray icon after opening MCP again")
            reopened.close()
            wait_for(lambda: not find_windows(class_name), "the reopened tray to close")


@unittest.skipUnless(os.name == "nt", "This integration test requires Windows.")
class KeyManagementTests(unittest.TestCase):
    def setUp(self):
        self.assertTrue(CLI.is_file(), f"CLI not found at {CLI}")
        self.instance = f"test-{uuid4().hex}"
        self.addCleanup(self.remove_instance_state)

    def remove_instance_state(self):
        listing = run_cli(self.instance, "key", "list")
        if listing.returncode == 0:
            for key in json.loads(listing.stdout)["keys"]:
                run_cli(self.instance, "key", "remove", key["name"], "--yes")
        shutil.rmtree(
            Path(os.environ["LOCALAPPDATA"]) / "GPUtw-MCP" / self.instance, ignore_errors=True
        )

    def add_key(self, name, *options):
        secret = f"gputw_live_{uuid4().hex}"
        added = run_cli(
            self.instance, "key", "add", name, "--stdin", "--no-check", *options,
            stdin=secret + "\n",
        )
        self.assertEqual(added.returncode, 0, added.stderr)
        self.assertNotIn(secret, added.stdout + added.stderr)
        return secret

    def test_cli_adds_lists_and_removes_a_key(self):
        secret = self.add_key("itest", "--default")
        keys = json.loads(run_cli(self.instance, "key", "list").stdout)["keys"]
        self.assertEqual(
            [(key["name"], key["default"], key["tail"]) for key in keys],
            [("itest", True, secret[-4:])],
        )
        self.assertEqual(run_cli(self.instance, "key", "remove", "itest").returncode, 2)
        removed = run_cli(self.instance, "key", "remove", "itest", "--yes")
        self.assertEqual(removed.returncode, 0, removed.stderr)
        self.assertEqual(json.loads(run_cli(self.instance, "key", "list").stdout)["keys"], [])

    def test_key_arguments_are_refused_without_echo(self):
        secret = f"gputw_live_{uuid4().hex}"
        for command in (
            [str(CLI), "key", "add", "x", secret],
            [str(EXE), "--stdio", "--key", secret],
        ):
            result = subprocess.run(
                command,
                env=isolated_env(self.instance),
                stdin=subprocess.DEVNULL,
                capture_output=True,
                text=True,
                encoding="utf-8",
                timeout=30,
            )
            self.assertEqual(result.returncode, 2, command[0])
            self.assertNotIn(secret[len("gputw_live_"):], result.stdout + result.stderr)

    def test_missing_named_key_refuses_to_start(self):
        result = subprocess.run(
            [str(EXE), "--stdio", "--key", "missing"],
            env=isolated_env(self.instance),
            input="",
            capture_output=True,
            text=True,
            encoding="utf-8",
            timeout=30,
        )
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("gputw-mcp-cli key add missing", result.stderr)

    def test_connections_report_the_named_key(self):
        self.add_key("itest")
        session = Session(self.instance, "--key", "itest")
        self.addCleanup(session.cleanup)
        session.initialize()

        def connections():
            return json.loads(run_cli(self.instance, "connections").stdout)["connections"]

        listed = wait_for(connections, "the connection to be registered")
        self.assertEqual(
            [(item["pid"], item["key"], item["source"]) for item in listed],
            [(session.process.pid, "itest", "flag")],
        )
        session.close()
        wait_for(lambda: not connections(), "the connection entry to disappear")


@unittest.skipUnless(os.name == "nt", "This integration test requires Windows.")
class SkillInstallTests(unittest.TestCase):
    def setUp(self):
        self.assertTrue(CLI.is_file(), f"CLI not found at {CLI}")
        self.bundle = EXE.parent / "skill"
        self.instance = f"test-{uuid4().hex}"
        self.project = Path(tempfile.mkdtemp(prefix="gputw-skill-")).resolve()
        self.addCleanup(shutil.rmtree, self.project, ignore_errors=True)
        self.addCleanup(
            shutil.rmtree,
            Path(os.environ["LOCALAPPDATA"]) / "GPUtw-MCP" / self.instance,
            ignore_errors=True,
        )

    def skill(self, *arguments):
        result = run_cli(self.instance, "skill", *arguments)
        return result.returncode, json.loads(result.stdout), result.stderr

    def test_install_update_pin_and_list(self):
        pins = json.loads(EXE.with_name("upstream.json").read_text(encoding="utf-8-sig"))["skill"]
        code, installed, stderr = self.skill("install", str(self.project))
        self.assertEqual(code, 0, stderr)
        self.assertEqual(installed["version"], pins["version"])
        claude = self.project / ".claude" / "skills" / "gputw"
        agents = self.project / ".agents" / "skills" / "gputw"
        for pin in pins["files"]:
            relative = Path(*pin["path"].split("/"))
            self.assertEqual((claude / relative).read_bytes(), (self.bundle / relative).read_bytes())
            self.assertTrue((agents / relative).is_file(), pin["path"])
        commands = [pin["path"].split("/")[-1] for pin in pins["files"]
                    if pin["path"].startswith("commands/gputw-")]
        self.assertTrue(commands)
        for name in commands:
            self.assertTrue((self.project / ".claude" / "commands" / name).is_file(), name)
        self.assertFalse((claude / "mcp").exists())
        marker = json.loads((agents / ".gputw-skill.json").read_text(encoding="utf-8"))
        self.assertEqual(marker["skill"]["commit"], pins["commit"])
        self.assertEqual(marker["agents"], ["codex", "gemini"])

        skill_md = agents / "SKILL.md"
        skill_md.write_text("local notes\n", encoding="utf-8")
        _, status, _ = self.skill("status", str(self.project))
        self.assertEqual(status["projects"][0]["state"], "local-changes")
        _, diff, _ = self.skill("diff", str(self.project))
        self.assertIn("-local notes", diff["files"][0]["diff"])
        code, kept, stderr = self.skill("update", str(self.project))
        self.assertEqual(code, 0, stderr)
        self.assertIn(".agents/skills/gputw/SKILL.md", kept["projects"][0]["copies"][1]["kept"])
        self.assertEqual(skill_md.read_text(encoding="utf-8"), "local notes\n")
        code, _, stderr = self.skill(
            "update", str(self.project), "--force", ".agents/skills/gputw/SKILL.md"
        )
        self.assertEqual(code, 0, stderr)
        self.assertEqual(skill_md.read_bytes(), (self.bundle / "SKILL.md").read_bytes())

        self.assertTrue(self.skill("pin", str(self.project))[1]["pinned"])
        _, listed, _ = self.skill("list")
        self.assertEqual(
            [(Path(item["project"]), item["pinned"]) for item in listed["projects"]],
            [(self.project, True)],
        )
        _, bulk, _ = self.skill("update", "--all")
        self.assertEqual([Path(path) for path in bulk["skipped"]], [self.project])

    def test_folders_without_a_marker_are_refused(self):
        clone = self.project / ".agents" / "skills" / "gputw"
        clone.mkdir(parents=True)
        (clone / "SKILL.md").write_text("my clone", encoding="utf-8")
        code, result, _ = self.skill("install", str(self.project), "--agent", "codex")
        self.assertEqual(code, 1)
        self.assertEqual(result["error"]["code"], "unmanaged")
        self.assertEqual((clone / "SKILL.md").read_text(encoding="utf-8"), "my clone")
        self.assertEqual(self.skill("list")[1]["projects"], [])


@unittest.skipUnless(os.name == "nt", "This integration test requires Windows.")
class WebAccessTests(unittest.TestCase):
    """Web access on this computer only. Nothing here opens a tunnel."""

    # They read local files or open a root shell, so a URL must never offer them.
    WITHHELD = {"upload-to-vault", "exec-in-instance"}

    def setUp(self):
        self.assertTrue(CLI.is_file(), f"CLI not found at {CLI}")
        self.instance = f"test-{uuid4().hex}"
        self.data = Path(os.environ["LOCALAPPDATA"]) / "GPUtw-MCP" / self.instance
        self.addCleanup(self.remove_instance_state)
        with socket.socket() as probe:
            probe.bind(("127.0.0.1", 0))
            self.port = probe.getsockname()[1]
        # An invented key, so that a real one on this computer is never used.
        added = run_cli(
            self.instance, "key", "add", "itest", "--stdin", "--no-check",
            stdin=f"gputw_live_{uuid4().hex}\n",
        )
        self.assertEqual(added.returncode, 0, added.stderr)
        self.web("set", "--mode", "local", "--port", str(self.port), "--key", "itest")

    def remove_instance_state(self):
        run_cli(self.instance, "web", "stop")
        run_cli(self.instance, "web", "token", "--clear")
        run_cli(self.instance, "key", "remove", "itest", "--yes")
        delete_credential(self.instance, "web/url-secret")
        shutil.rmtree(self.data, ignore_errors=True)

    def web(self, *arguments, code=0):
        result = run_cli(self.instance, "web", *arguments)
        self.assertEqual(result.returncode, code, result.stdout + result.stderr)
        return json.loads(result.stdout)

    def request(self, method, path, body=None, **headers):
        connection = HTTPConnection("127.0.0.1", self.port, timeout=TIMEOUT)
        self.addCleanup(connection.close)
        headers = {name.replace("_", "-"): value for name, value in headers.items()}
        if body is not None:
            headers.setdefault("Content-Type", "application/json")
        connection.request(method, path, None if body is None else json.dumps(body), headers)
        response = connection.getresponse()
        content = response.read()
        return response.status, json.loads(content) if content else None

    def call(self, path, request_id, method, **params):
        message = {"jsonrpc": "2.0", "id": request_id, "method": method, "params": params}
        status, answer = self.request("POST", path, message)
        self.assertEqual((status, answer["id"]), (200, request_id))
        return answer

    def test_a_url_serves_the_official_server(self):
        self.assertEqual(self.web("url", code=1)["error"]["code"], "no-url")
        started = self.web("start")
        self.assertEqual((started["state"], started["mode"]), ("ready", "local"))
        url = self.web("url")["url"]
        prefix = f"http://127.0.0.1:{self.port}"
        self.assertTrue(url.startswith(f"{prefix}/mcp/"), url)
        path = url.removeprefix(prefix)
        secret = path.removeprefix("/mcp/")
        self.assertEqual(len(secret), 43)
        self.assertNotIn(secret, json.dumps(started) + json.dumps(self.web("status")))
        self.assertEqual(self.web("start", code=1)["error"]["code"], "already-running")

        upstream = json.loads(EXE.with_name("upstream.json").read_text(encoding="utf-8-sig"))
        initialized = self.call(
            path, 0, "initialize", protocolVersion="2025-11-25", capabilities={},
            clientInfo={"name": "web-test", "version": "1"},
        )["result"]
        self.assertEqual(initialized["protocolVersion"], "2025-11-25")
        self.assertEqual(initialized["serverInfo"]["version"], upstream["mcpVersion"])
        ready = {"jsonrpc": "2.0", "method": "notifications/initialized"}
        self.assertEqual(self.request("POST", path, ready), (202, None))

        # Fails when a new official tool still has to be checked; see web/bridge.rs.
        session = Session(self.instance, "--key", "itest")
        self.addCleanup(session.cleanup)
        session.initialize()
        official = {tool["name"] for tool in session.list_tools()}
        session.close()
        offered = {tool["name"] for tool in self.call(path, 0, "tools/list")["result"]["tools"]}
        self.assertEqual(offered, official - self.WITHHELD)
        for name in self.WITHHELD:
            arguments = {"localPath": str(EXE.with_name("README.md")), "vaultPath": "x"}
            refused = self.call(path, "a", "tools/call", name=name, arguments=arguments)
            self.assertIn("error", refused)

        # Refused here, before the official server could put it into the path of an API request.
        escape = self.call(
            path, 1, "tools/call", name="get-instance-status", arguments={"instanceId": "../x?"}
        )
        self.assertEqual(escape["error"]["message"], "Invalid instanceId")

        # A client with a newer protocol falls back after this answer.
        discover = {"jsonrpc": "2.0", "id": 1, "method": "server/discover"}
        status, _ = self.request("POST", path, discover, MCP_Protocol_Version="2026-07-28")
        self.assertEqual(status, 400)

        for wrong in ("/", "/mcp", path[:-1], f"{path}/", f"/.well-known/oauth-protected-resource{path}"):
            self.assertEqual(self.request("GET", wrong), (404, None), wrong)
            self.assertEqual(self.request("POST", wrong, ready), (404, None), wrong)
        self.assertEqual(self.request("GET", path)[0], 405)
        self.assertEqual(self.request("POST", path, ready, Origin="https://evil.test")[0], 403)

        log = (self.data / "web-access.log").read_text(encoding="utf-8")
        self.assertNotIn(secret, log)
        self.assertIn("tools/call refused", log)

        self.web("renew")
        wait_for(lambda: self.request("POST", path, ready)[0] == 404, "the old URL to stop working")
        renewed = self.web("url")["url"].removeprefix(prefix)
        self.assertEqual(self.request("POST", renewed, ready)[0], 202)

        self.assertEqual(self.web("stop")["state"], "off")
        self.assertEqual(self.web("status")["state"], "off")
        with self.assertRaises(OSError):
            self.request("GET", "/")

    def test_custom_images_follow_the_setting(self):
        # Every call here is refused before it could reach the GPUtw API.
        image = {"dockerImage": "example/image:1"}
        private = {**image, "registryAuth": {"username": "u", "password": "p-itest"}}
        instance = {"instanceId": "00000000-0000-4000-8000-000000000000"}

        def refused(path, tool, custom_image):
            arguments = {**instance, "customImage": custom_image}
            result = self.call(path, 1, "tools/call", name=tool, arguments=arguments)["result"]
            self.assertTrue(result["isError"], result)
            return result["content"][0]["text"]

        def offered(path):
            tools = self.call(path, 1, "tools/list")["result"]["tools"]
            for tool in tools:
                self.assertNotIn('"registryAuth":', json.dumps(tool))
                # The schemas refer to parts of themselves. Those parts must still be there.
                for reference in re.findall(r'"\$ref": "#/([^"]+)"', json.dumps(tool)):
                    part = tool["inputSchema"]
                    for step in reference.split("/"):
                        self.assertIn(step, part, reference)
                        part = part[step]
            return {tool["name"] for tool in tools if "customImage" in tool["inputSchema"].get("properties", {})}

        both = {"create-instance", "switch-instance-image"}
        for choice, allowed in (
            ("disabled", set()), ("create-only", {"create-instance"}), ("create-and-switch", both),
        ):
            # Off without having been chosen.
            if choice != "disabled":
                self.web("set", "--custom-images", choice)
            self.assertEqual(self.web("status")["settings"]["customImages"], choice)
            self.web("start")
            path = "/mcp/" + self.web("url")["url"].split("/mcp/")[1]
            self.assertEqual(offered(path), allowed)
            for tool in both:
                self.assertIn("registryAuth" if tool in allowed else "customImage", refused(path, tool, private))
                if tool not in allowed:
                    self.assertIn("customImage", refused(path, tool, image))
            self.web("stop")
        log = (self.data / "web-access.log").read_text(encoding="utf-8")
        self.assertIn("tools/call create-instance refused: registryAuth", log)
        self.assertNotIn("p-itest", log)

    def test_only_this_computer_can_connect(self):
        self.web("start")
        addresses = {
            item[4][0] for item in socket.getaddrinfo(socket.gethostname(), None, socket.AF_INET)
        } - {"127.0.0.1"}
        for address in addresses:
            with self.assertRaises(OSError, msg=address):
                socket.create_connection((address, self.port), 1).close()

    def test_starts_that_cannot_work_say_why(self):
        with socket.socket() as other:
            other.bind(("127.0.0.1", self.port))
            other.listen()
            error = self.web("start", code=1)["error"]
            self.assertEqual(error["code"], "port-in-use")
            suggested = {int(n) for n in re.findall(r"\d{4,5}", error["message"])} - {self.port}
            self.assertEqual(len(suggested), 1, error)
            with socket.socket() as free:
                free.bind(("127.0.0.1", suggested.pop()))
            self.assertEqual(self.web("status")["settings"]["port"], self.port)
        self.web("set", "--mode", "temporary")
        self.assertEqual(self.web("start", code=1)["error"]["code"], "cloudflared-missing")
        self.assertEqual(self.web("status")["state"], "off")

    def test_stopping_gputw_mcp_also_ends_web_access(self):
        self.web("start")
        tray = wait_for(
            lambda: find_windows(f"GPUtwMcpTrayWindow.{self.instance}"), "the tray window"
        )[0]
        listed = json.loads(run_cli(self.instance, "connections").stdout)["connections"]
        self.assertEqual([(item["client"], item["key"]) for item in listed], [("web-access", "itest")])
        # What "Stop GPUtw MCP" in the menu does.
        self.assertTrue(user.PostMessageW(tray, 0x0010, 0, 0))
        wait_for(lambda: self.web("status")["state"] == "off", "web access to end")


if __name__ == "__main__":
    unittest.main()
