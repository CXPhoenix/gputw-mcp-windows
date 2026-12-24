"""Run with Python 3.10+ on Linux or macOS after package-unix.ps1.

GPUTW_MCP_TEST_EXE names another gputw-mcp to test. The web access test needs a key store and is
skipped without one. It saves an invented key in an isolated test group and removes it again.
"""

import json
import os
import platform
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from http.client import HTTPConnection
from pathlib import Path
from queue import Empty, Queue
from uuid import uuid4


ROOT = Path(__file__).resolve().parents[1]
MACOS = sys.platform == "darwin"
PLATFORM = "-".join((
    "macos" if MACOS else "linux",
    "arm64" if platform.machine() in ("arm64", "aarch64") else "x64",
))
# Absolute, because some tests run it from another folder.
EXE = Path(os.environ.get(
    "GPUTW_MCP_TEST_EXE", ROOT / "dist" / PLATFORM / "GPUtw-MCP/gputw-mcp"
)).absolute()
CLI = EXE.with_name("gputw-mcp-cli")
TIMEOUT = 15


def wait_for(condition, description):
    deadline = time.monotonic() + TIMEOUT
    while time.monotonic() < deadline:
        if result := condition():
            return result
        time.sleep(0.05)
    raise AssertionError(f"Timed out waiting for {description}.")


def processes():
    """The parent and the command line of every live process."""
    listing = subprocess.run(
        ["ps", "-A", "-o", "pid=,ppid=,stat=,args="],
        capture_output=True, text=True, errors="replace", check=True,
    ).stdout
    found = {}
    for line in listing.splitlines():
        pid, parent, state, *command = line.split(None, 3)
        # In a container, nobody may collect a process whose parent was killed.
        if not state.startswith("Z"):
            found[int(pid)] = (int(parent), "".join(command))
    return found


class Session:
    def __init__(self, env, exe=EXE):
        self.process = subprocess.Popen(
            [str(exe), "--stdio"],
            env=env,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            encoding="utf-8",
        )
        self.errors = []
        self.messages = Queue()
        self.readers = [
            threading.Thread(target=self.read_output, daemon=True),
            threading.Thread(target=self.read_errors, daemon=True),
        ]
        for reader in self.readers:
            reader.start()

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
            self.readers[1].join(0.5)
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
                "clientInfo": {"name": "unix-test", "version": "1"},
            },
        )
        result = self.response(1)
        self.send(method="notifications/initialized")
        return result

    def tools(self):
        self.send(id=2, method="tools/list")
        return {tool["name"] for tool in self.response(2)["tools"]}

    def node_pid(self):
        return wait_for(
            lambda: next(
                (
                    pid
                    for pid, (parent, command) in processes().items()
                    if parent == self.process.pid and "runtime/node" in command
                ),
                None,
            ),
            "the official Node.js child process",
        )

    def cleanup(self):
        if self.process.poll() is None:
            self.process.kill()
        self.process.wait(TIMEOUT)
        for reader in self.readers:
            reader.join(1)
        for stream in (self.process.stdin, self.process.stdout, self.process.stderr):
            stream.close()


@unittest.skipIf(os.name == "nt", "This integration test requires Linux or macOS.")
class UnixTest(unittest.TestCase):
    def setUp(self):
        self.assertTrue(EXE.is_file(), f"Launcher not found at {EXE}")
        self.folder = Path(tempfile.mkdtemp(prefix="gputw-mcp-")).resolve()
        self.addCleanup(shutil.rmtree, self.folder, ignore_errors=True)
        self.home = self.folder / "home"
        self.home.mkdir()
        self.instance = f"test-{uuid4().hex}"
        # What MCP clients pass on, and no more.
        self.env = {
            "HOME": str(self.home),
            "PATH": "/usr/bin:/bin",
            "GPUTW_MCP_INSTANCE": self.instance,
        }

    def cli(self, *arguments, stdin=None, program=CLI):
        options = {"input": stdin} if stdin is not None else {"stdin": subprocess.DEVNULL}
        result = subprocess.run(
            [str(program), "--json", *arguments],
            env=self.env,
            capture_output=True,
            text=True,
            encoding="utf-8",
            timeout=60,
            **options,
        )
        self.assertTrue(result.stdout, result.stderr)
        return result.returncode, json.loads(result.stdout), result.stderr

    def session(self, exe=EXE):
        session = Session(self.env, exe)
        self.addCleanup(session.cleanup)
        return session

    def connections(self):
        code, listed, stderr = self.cli("connections")
        self.assertEqual(code, 0, stderr)
        return [item["pid"] for item in listed["connections"]]

    def assert_ends(self, pid):
        wait_for(lambda: pid not in processes(), f"process {pid} to end")


class ConnectionTests(UnixTest):
    def test_a_minimal_environment_is_enough(self):
        upstream = json.loads(EXE.with_name("upstream.json").read_text(encoding="utf-8"))
        session = self.session()
        server = session.initialize()["serverInfo"]
        self.assertEqual(server["version"], upstream["mcpVersion"])
        self.assertIn("list-gpus", session.tools())
        # The server writes only protocol messages to standard output.
        self.assertTrue(session.messages.empty())

    def test_a_connection_is_listed_until_its_client_leaves(self):
        first, second = self.session(), self.session()
        for session in (first, second):
            session.initialize()
        node = first.node_pid()
        self.assertCountEqual(self.connections(), [first.process.pid, second.process.pid])

        first.process.stdin.close()
        self.assertEqual(first.process.wait(TIMEOUT), 0, "".join(first.errors))
        self.assert_ends(node)
        self.assertEqual(self.connections(), [second.process.pid])

    def test_nothing_is_left_after_the_launcher_is_killed(self):
        session = self.session()
        session.initialize()
        node = session.node_pid()
        self.assertEqual(self.connections(), [session.process.pid])

        session.process.send_signal(signal.SIGKILL)
        session.process.wait(TIMEOUT)
        self.assertEqual(self.connections(), [])
        self.assert_ends(node)

    def test_links_from_another_folder_find_the_package(self):
        programs = self.folder / "bin"
        programs.mkdir()
        launcher, cli = programs / "gputw", programs / "gputw-mcp-cli"
        launcher.symlink_to(EXE)
        cli.symlink_to(CLI)
        self.assertIn("list-gpus", self.initialized(launcher).tools())
        code, version, stderr = self.cli("--version", program=cli)
        self.assertEqual(code, 0, stderr)
        self.assertRegex(version["version"], r"^\d+\.\d+\.\d+$")
        # Commands name the real program, which stays where it is when the link goes.
        _, command, _ = self.cli("key", "command", "--client", "json", program=cli)
        server = command["config"]["mcpServers"]["gputw"]
        self.assertEqual(server["command"], str(EXE.resolve()))

    def initialized(self, exe):
        session = self.session(exe)
        session.initialize()
        return session


class CommandTests(UnixTest):
    def test_registration_commands_work_in_a_shell(self):
        programs = self.folder / "bin"
        programs.mkdir()
        claude = programs / "claude"
        claude.write_text('#!/bin/sh\nprintf \'%s\\n\' "$@"\n', encoding="utf-8")
        claude.chmod(0o755)
        shell_env = {**self.env, "PATH": f"{programs}:{self.env['PATH']}"}

        moved = self.folder / "it's $HOME" / "GPUtw-MCP"
        moved.mkdir(parents=True)
        shutil.copy2(EXE, moved)
        (moved / CLI.name).symlink_to(EXE.name)
        for folder in (EXE.parent, moved):
            command = subprocess.run(
                [str(folder / CLI.name), "key", "command", "--client", "claude"],
                env=self.env, capture_output=True, text=True, encoding="utf-8", timeout=30,
            )
            self.assertEqual(command.returncode, 0, command.stderr)
            shell = subprocess.run(
                ["sh", "-c", command.stdout],
                env=shell_env, capture_output=True, text=True, encoding="utf-8", timeout=30,
            )
            self.assertEqual(shell.returncode, 0, shell.stderr)
            self.assertEqual(
                shell.stdout.splitlines(),
                ["mcp", "add", "--scope", "user", "gputw", "--",
                 str(folder.resolve() / EXE.name), "--stdio"],
            )

    @unittest.skipIf(MACOS, "macOS always has a keychain.")
    def test_without_a_key_store_the_client_sets_the_key(self):
        self.env["DBUS_SESSION_BUS_ADDRESS"] = "unix:path=/nonexistent/bus"
        code, result, _ = self.cli("key", "list")
        self.assertEqual(code, 1)
        self.assertEqual(result["error"]["code"], "vault-unavailable")

        self.env["GPUTW_API_KEY"] = f"gputw_live_{uuid4().hex}"
        session = self.session()
        session.initialize()
        _, listed, _ = self.cli("connections")
        self.assertEqual(
            [(item["key"], item["source"]) for item in listed["connections"]],
            [(None, "client-env")],
        )

    def test_the_skill_is_installed_into_a_project(self):
        pins = json.loads(EXE.with_name("upstream.json").read_text(encoding="utf-8"))["skill"]
        project = self.folder / "project"
        project.mkdir()
        code, installed, stderr = self.cli("skill", "install", str(project))
        self.assertEqual(code, 0, stderr)
        self.assertEqual(installed["version"], pins["version"])
        for pin in pins["files"]:
            expected = (EXE.parent / "skill" / pin["path"]).read_bytes()
            for agent in (".claude", ".agents"):
                copy = project / agent / "skills" / "gputw" / pin["path"]
                self.assertEqual(copy.read_bytes(), expected, copy)

        changed = project / ".agents" / "skills" / "gputw" / "SKILL.md"
        changed.write_text("local notes\n", encoding="utf-8")
        _, status, _ = self.cli("skill", "status", str(project))
        self.assertEqual(status["projects"][0]["state"], "local-changes")
        code, _, stderr = self.cli("skill", "update", str(project))
        self.assertEqual(code, 0, stderr)
        self.assertEqual(changed.read_text(encoding="utf-8"), "local notes\n")


class WebAccessTests(UnixTest):
    """Web access on this computer only. Nothing here opens a tunnel."""

    def setUp(self):
        super().setUp()
        if MACOS:
            # The login keychain belongs to the real home folder. The test group keeps apart
            # what is stored there.
            self.env["HOME"] = os.path.expanduser("~")
            data = Path.home() / "Library/Application Support/GPUtw-MCP" / self.instance
            self.addCleanup(shutil.rmtree, data, ignore_errors=True)
        elif bus := os.environ.get("DBUS_SESSION_BUS_ADDRESS"):
            self.env["DBUS_SESSION_BUS_ADDRESS"] = bus
        with socket.socket() as probe:
            probe.bind(("127.0.0.1", 0))
            self.port = probe.getsockname()[1]
        # An invented key, so that a real one on this computer is never used.
        code, added, stderr = self.cli(
            "key", "add", "itest", "--stdin", "--no-check", stdin=f"gputw_live_{uuid4().hex}\n"
        )
        if code and added["error"]["code"] == "vault-unavailable":
            self.skipTest("There is no key store.")
        self.assertEqual(code, 0, stderr)
        self.addCleanup(self.remove_secrets)
        self.web("set", "--mode", "local", "--port", str(self.port), "--key", "itest")

    def remove_secrets(self):
        self.cli("web", "stop")
        self.cli("key", "remove", "itest", "--yes")
        # No command removes the secret of the URL.
        vault = f"GPUtw MCP.{self.instance}/web/"
        command = (
            ["security", "delete-generic-password", "-s", vault, "-a", "url-secret"]
            if MACOS
            else ["secret-tool", "clear", "application", "gputw-mcp", "vault", vault]
        )
        if shutil.which(command[0]):
            subprocess.run(command, capture_output=True, timeout=30)

    def web(self, *arguments, code=0):
        returned, result, stderr = self.cli("web", *arguments)
        self.assertEqual(returned, code, f"{result} {stderr}")
        return result

    def post(self, path, message):
        connection = HTTPConnection("127.0.0.1", self.port, timeout=TIMEOUT)
        self.addCleanup(connection.close)
        connection.request(
            "POST", path, json.dumps(message), {"Content-Type": "application/json"}
        )
        response = connection.getresponse()
        content = response.read()
        return response.status, json.loads(content) if content else None

    def start(self):
        started = self.web("start")
        self.assertEqual((started["state"], started["mode"]), ("ready", "local"))
        prefix = f"http://127.0.0.1:{self.port}"
        url = self.web("url")["url"]
        self.assertTrue(url.startswith(f"{prefix}/mcp/"), url)
        return url.removeprefix(prefix)

    def test_a_url_serves_the_official_server(self):
        path = self.start()
        listing = {"jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {}}
        status, answer = self.post(path, listing)
        self.assertEqual(status, 200)
        self.assertIn("list-gpus", {tool["name"] for tool in answer["result"]["tools"]})
        self.assertEqual(self.post(path[:-1], listing), (404, None))
        self.assertEqual(self.web("start", code=1)["error"]["code"], "already-running")

        self.assertEqual(self.web("stop")["state"], "off")
        self.assertEqual(self.web("status")["state"], "off")
        with self.assertRaises(OSError):
            self.post(path, listing)

    def test_web_access_that_was_killed_is_off(self):
        self.start()
        _, listed, _ = self.cli("connections")
        self.assertEqual(
            [(item["client"], item["key"]) for item in listed["connections"]],
            [("web-access", "itest")],
        )
        host = listed["connections"][0]["pid"]
        workers = [pid for pid, (parent, _) in processes().items() if parent == host]
        self.assertTrue(workers)
        os.kill(host, signal.SIGKILL)
        for pid in (host, *workers):
            self.assert_ends(pid)
        self.assertEqual(self.web("status")["state"], "off")
        self.start()


if __name__ == "__main__":
    unittest.main()
