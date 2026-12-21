"""Offline controls for the session Gate OUT (AET-157). No Android process."""
import io
from pathlib import Path
import runpy
import struct
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
SESSION = runpy.run_path(str(ROOT / "tools/android_session/session.py"),
                         init_globals={"HOSTED": ("worker", "window")})


def area(value):
    # One Bionic prop_info: serial with the length on top, 92 value bytes, name.
    return b"\0" * 8 + struct.pack("<I", len(value) << 24) + value.ljust(92, b"\0") + b"sys.powerctl\0"


class Server:
    def __init__(self, logs, value=None, exit_code=None):
        self.stdin, self.logs, self.value, self.exit_code = io.BytesIO(), logs, value, exit_code

    def poll(self):
        # The framework writes sys.powerctl only after the S command arrived.
        if self.value is not None and self.stdin.getvalue() == b"S":
            target = self.logs / "session/dev/__properties__/u:object_r:powerctl_prop:s0"
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(area(self.value))
        return self.exit_code


class InterruptServer(Server):
    def kill(self):
        self.exit_code = -9

    def wait(self, timeout):
        return self.exit_code


class GateOut(unittest.TestCase):
    def setUp(self):
        self.events = []
        self.directory = tempfile.TemporaryDirectory()
        self.logs = Path(self.directory.name)
        (self.logs / "session/data/system/users/0").mkdir(parents=True)
        (self.logs / "session/data/system/packages.list").write_bytes(b"")
        # run_path returns a copy: patch the functions' own module globals.
        SESSION["request_shutdown"].__globals__.update(SHUTDOWN_DEADLINE=0.3, await_line=lambda *a, **k: None,
                       activation_event=lambda logs, event, *a: self.events.append(event))

    def tearDown(self):
        self.directory.cleanup()

    def test_framework_shutdown_and_clean_drain_complete_in_order(self):
        SESSION["request_shutdown"](Server(self.logs, b"shutdown,aether-session"), self.logs)
        self.assertEqual(self.events, ["session.shutdown.requested", "session.drain.completed"])

    def test_missing_powerctl_expires_the_drain(self):
        with self.assertRaisesRegex(RuntimeError, "drenagem expirada"):
            SESSION["request_shutdown"](Server(self.logs), self.logs)
        self.assertNotIn("session.drain.completed", self.events)

    def test_powerctl_never_hides_an_interrupted_write(self):
        (self.logs / "session/data/system/packages.list.tmp").write_bytes(b"")
        with self.assertRaisesRegex(RuntimeError, "drenagem incompleta: 1 .* packages.list.tmp"):
            SESSION["request_shutdown"](Server(self.logs, b"shutdown,"), self.logs)
        (self.logs / "session/data/system/packages.list.tmp").unlink()
        (self.logs / "session/data/system/users/0/settings.xml.new").write_bytes(b"")
        with self.assertRaisesRegex(RuntimeError, "users/0/settings.xml.new"):
            SESSION["request_shutdown"](Server(self.logs, b"shutdown,"), self.logs)

    def test_interruption_is_not_drain_and_power_area_is_unchanged(self):
        target = self.logs / "session/dev/__properties__/u:object_r:powerctl_prop:s0"
        target.parent.mkdir(parents=True)
        target.write_bytes(bytes(128))
        server = InterruptServer(self.logs)
        SESSION["request_shutdown"](server, self.logs, interrupt=True)
        self.assertEqual(server.exit_code, -9)
        self.assertEqual(target.read_bytes(), bytes(128))
        self.assertEqual(self.events, ["session.shutdown.requested", "control.shutdown.interrupt.requested",
                                      "control.shutdown.interrupted"])
        self.assertNotIn("session.drain.completed", self.events)

    def test_late_interruption_never_qualifies(self):
        target = self.logs / "session/dev/__properties__/u:object_r:powerctl_prop:s0"
        target.parent.mkdir(parents=True)
        target.write_bytes(bytes(128))
        server = InterruptServer(self.logs, b"shutdown,")
        with self.assertRaisesRegex(RuntimeError, "reached too late"):
            SESSION["request_shutdown"](server, self.logs, interrupt=True)
        self.assertIsNone(server.exit_code)
        self.assertNotIn("control.shutdown.interrupted", self.events)

    def test_server_lost_before_powerctl_is_not_a_drain(self):
        with self.assertRaisesRegex(RuntimeError, "exited before sys.powerctl"):
            SESSION["request_shutdown"](Server(self.logs, exit_code=-9), self.logs)


if __name__ == "__main__":
    unittest.main()
