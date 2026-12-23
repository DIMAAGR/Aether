"""Darwin subgates in isolation. No APK, no sandbox exceptions."""
from contextlib import ExitStack
import hashlib
import json
import os
import re
import socket
import struct
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile
import time
import unittest
import xml.etree.ElementTree as ET

domain = runpy.run_path(str(Path(__file__).with_name("binder-domain.py")))
read = domain["inode_identity"]
wait = domain["await_line"]


class Readiness(unittest.TestCase):
    def test_framework_vintf_matches_managed_reference_without_extending_old_profiles(self):
        payload = domain["framework_vintf_payload"]
        hosted = runpy.run_path(str(domain["ROOT"] / "tools/android_session/session.py"),
                                init_globals={"HOSTED": ("worker", "window")})["framework_vintf_payload"]
        def declarations(data):
            manifest = ET.fromstring(data)
            self.assertEqual(manifest.attrib["type"], "framework")
            names = [(hal.findtext("name"), hal.findtext("version")) for hal in manifest.findall("hal")]
            self.assertEqual(len(names), len(set(names)))
            return names
        stats = [("android.frameworks.stats", "2")]
        keys = stats + [("android.system.keystore2", "4")]
        self.assertEqual(declarations(payload(None, False)), stats)
        self.assertEqual(declarations(payload(None, True)), stats)
        self.assertEqual(declarations(payload("reopen", False)), keys)
        self.assertEqual(declarations(hosted("reopen", True)), keys)
        expected = keys + [("android.frameworks.location.altitude", "2")]
        self.assertEqual(declarations(payload("reopen", True)), expected)
        self.assertEqual(declarations(payload("create", True)), expected)

    def test_visual_install_profile(self):
        select = domain["hosted_visual_install"]
        for digest in domain["VISUAL_FILES"]:
            install = ("dir", digest)
            self.assertTrue(select(install, "hosted", False, False))
            self.assertFalse(select(install, "hosted", False, True))
            self.assertFalse(select(install, "hosted", True, False))
            self.assertFalse(select(install, "direct", False, False))
            self.assertFalse(select((*install, "component"), "hosted", False, False))
        for request in (None, (), ("dir",), ("dir", "0" * 64)):
            self.assertFalse(select(request, "hosted", False, False))

    def setUp(self):
        root = tempfile.TemporaryDirectory()
        self.addCleanup(root.cleanup)
        self.path = Path(root.name) / "trace"
        self.path.touch()

    def writer(self, code):
        with self.path.open("ab") as out:
            child = subprocess.Popen([sys.executable, "-c", "import os,time;" + code], stdout=out)
        self.addCleanup(child.wait, 2)
        self.addCleanup(child.kill)
        return child

    def test_private_apex_validation(self):
        root = self.path.parent
        api = runpy.run_path(str(domain["ROOT"] / "tests/fixtures/aosp-profile/apex-tools/projection.py"))
        verify, refused = api["verify_existing"], api["Refused"]
        source, tree = root / "published", root / "private"
        source.mkdir()
        tree.mkdir()
        cert = dict(container_certificate="cert", payload_key="key")
        pins = {"fixture": dict(state="active", **cert)}
        digest = hashlib.sha256(b"container").hexdigest()
        record = dict(module="fixture", hashtree_root="root", container_sha256=digest, **cert)
        (source / "container.apex").write_bytes(b"container")
        (source / "record.json").write_text(json.dumps(record))
        entry = "dir\t/\t0755\t0\t0\tlabel\t-\nfile\t/x\t0644\t0\t0\tlabel\t"
        data = (entry + hashlib.sha256(b"jar").hexdigest() + "\n").encode()
        (source / "entries.tsv").write_bytes(data)
        (tree / "x").write_bytes(b"jar")
        def check():
            return verify(source, record, pins, tree=tree)
        self.assertEqual(check(), data)
        pins["fixture"]["state"] = "revoked"
        self.assertRaises(refused, check)
        pins["fixture"]["state"] = "active"
        (source / "container.apex").write_bytes(b"corrupt")
        self.assertRaises(refused, check)
        (source / "container.apex").write_bytes(b"container")
        (tree / "extra").touch()
        self.assertRaises(refused, check)
        (tree / "extra").unlink()
        (tree / "x").write_bytes(b"other")
        self.assertRaises(refused, check)
        (tree / "x").unlink()
        (tree / "x").symlink_to(self.path)
        self.assertRaises(refused, check)
        (tree / "x").unlink()
        (tree / "x").write_bytes(b"jar")
        (source / "entries.tsv").write_bytes(data + data)
        self.assertRaises(refused, check)
        (source / "entries.tsv").write_bytes(data)
        self.assertEqual(check(), data)
        self.path.write_text("/apex/fixture/missing.jar\n/other.jar\n")
        self.assertRaises(refused, api["check_verified_classpaths"], self.path, [(tree, record)])

    def test_angle_withdrawal_and_peek(self):
        for request in (b"", b"D", b"?", b"DI"):
            with self.subTest(request=request), ExitStack() as scope:
                client, gpu = (scope.enter_context(end) for end in socket.socketpair())
                client.sendall(request)
                client.shutdown(socket.SHUT_WR)
                self.assertEqual(domain["angle_requested"](gpu), bool(request))
                self.assertEqual(gpu.recv(8), request)

    @unittest.skipUnless((domain["ROOT"] / "essentials/graphics/angle_display").exists(), "requires ANGLE provider")
    def test_angle_handoff_and_release(self):
        with ExitStack() as scope:
            gpu, client = socket.socketpair()
            scope.enter_context(gpu)
            scope.callback(client.close)
            client.settimeout(10)
            wire = (domain["ROOT"] / "essentials/graphics/gen/ops.h").read_text()
            hello = struct.pack("<7I", 12, 0, 0, 0, 1, 4, int(re.search(r"0x(\w+)u", wire)[1], 16))
            client.sendall(b"D" + hello)
            self.assertTrue(domain["angle_requested"](gpu))
            with ExitStack() as provider:
                domain["acquire_angle"](provider, gpu, self.path.parent)
                with client:
                    self.assertEqual(gpu.fileno(), -1)
                    self.assertEqual(client.recv(8, socket.MSG_WAITALL), hello[20:21] + b"\0\0\0" + hello[24:])

    def test_append_and_shared_wait(self):
        child = self.writer(r"time.sleep(.03);os.write(1,b're');time.sleep(.02);os.write(1,b'ady\n');time.sleep(1)")
        with ThreadPoolExecutor(2) as executor:
            first = executor.submit(wait, child, self.path, "ready", 1, True)
            with self.assertRaises(RuntimeError):
                wait(child, self.path, "absent", .01)
            first.result()
        self.assertIsNone(child.poll())

    def test_main_failure_precedes_marker(self):
        self.path.write_text('Exception in thread "main" failure\nD SystemServerTiming: Ready\n')
        with self.assertRaisesRegex(RuntimeError, "main terminated"):
            wait(self.writer("pass"), self.path, "D SystemServerTiming: Ready", 1, True)

    def test_substring_attachment_aborts_on_fatal_main_with_live_worker(self):
        child = self.writer(r"""os.write(1,b'Exception in thread "main" failure\n');time.sleep(3)""")
        with self.assertRaisesRegex(RuntimeError, "main terminated"):
            wait(child, self.path, "D SystemServerTiming: SetWindowManagerService", 1)
        self.assertIsNone(child.poll())

    def test_exit_drains_complete_lines_only(self):
        child = self.writer(r"os.write(1,b'ready later\nend\nready')")
        wait(child, self.path, "end", 1, True)
        with self.assertRaises(RuntimeError):
            wait(child, self.path, "ready", 1, True)

    def test_timeout_and_release(self):
        child = self.writer("time.sleep(5)")
        start = time.monotonic()
        count = len(os.listdir("/dev/fd"))
        for _ in range(8):
            with self.assertRaises(RuntimeError):
                wait(child, self.path, "absent", .01)
        self.assertEqual(len(os.listdir("/dev/fd")), count)
        self.assertLess(time.monotonic() - start, 2)

    def test_metadata_preparation_needs_pm_and_ams_only(self):
        pm = "V SystemServerTiming: StartPackageManagerService took to complete: 2ms"
        ams = "V SystemServerTiming: SetSystemProcess took to complete: 1ms"
        for lines in ([ams], [ams, pm], [pm], [pm, ams]):
            with self.subTest(lines=lines):
                self.path.write_text("")
                child = self.writer("print(" + repr("\n".join(lines)) + ")")
                if lines == [pm, ams]:
                    domain["await_package_services"](child, self.path)
                else:
                    with self.assertRaises(RuntimeError):
                        domain["await_package_services"](child, self.path)
                self.assertEqual(child.wait(timeout=2), 0)

    def test_package_offer_is_single_use_and_bounded(self):
        import socket
        for data in (None, b"", b"\x00", b"\x01\x01", b"\x01"):
            sender, receiver = socket.socketpair()
            with sender:
                if data is not None:
                    sender.sendall(data)
                    sender.shutdown(socket.SHUT_WR)
                if data == b"\x01":
                    domain["await_package_offers"](receiver, .1)
                else:
                    with self.assertRaises((TimeoutError, RuntimeError)):
                        domain["await_package_offers"](receiver, .01)
                self.assertEqual(receiver.fileno(), -1)

    def test_package_offers_stop_when_server_dies_with_sender_open(self):
        for partial in (b"", b"\x01"):
            sender, receiver = socket.socketpair()
            with sender, subprocess.Popen(["/bin/sleep", "0.1"]) as server:
                sender.sendall(partial)
                with self.assertRaisesRegex(RuntimeError, "SystemServer exited"):
                    domain["await_package_offers"](receiver, 3, server=server)
                self.assertEqual(receiver.fileno(), -1)

    def test_server_timing_is_not_client_acquisition(self):
        logs = self.path.parent
        for marker in ("SetSystemProcess took to complete: 1ms", "direct: acquired package",
                       "direct: acquired package and activity"):
            (logs / "installer.stdout").write_text(marker + "\n")
            child = self.writer("pass")
            child.wait(timeout=2)
            with self.assertRaises(RuntimeError):
                domain["await_package_client"](child, logs)

    def test_setup_channel_rejects_process_and_truncated_frames(self):
        from concurrent.futures import Future
        for frame in (bytes(31), b"\x01" + bytes(31)):
            notice = Future()
            with ExitStack() as stack:
                server, client = [stack.enter_context(end) for end in socket.socketpair()]
                client.sendall(frame)
                client.shutdown(socket.SHUT_WR)
                with self.assertRaises(RuntimeError):
                    domain["supervise_setup"](server, self.path, self.path, notice)
                self.assertFalse(notice.done())
                if len(frame) == 32:
                    self.assertEqual(client.recv(4), b"\xff" * 4)

    def test_setup_boot_requires_protected_user(self):
        from concurrent.futures import Future
        from unittest.mock import patch
        ack = domain["acknowledge_boot"]
        notice = Future()
        with ExitStack() as stack:
            server, client = [stack.enter_context(end) for end in socket.socketpair()]
            client.settimeout(1)
            records = {}
            with patch.dict(ack.__globals__, sealed_inventory=lambda _: records,
                            activation_event=lambda *_: None):
                with self.assertRaises(RuntimeError):
                    ack(server, self.path, self.path, notice)
                self.assertFalse(notice.done())
                records[domain["USER_ZERO"]] = ("sealed", 1, 0o771)
                client.sendall(bytes(32))
                client.shutdown(socket.SHUT_WR)
                domain["supervise_setup"](server, self.path, self.path, notice)
                self.assertEqual(notice.result(timeout=1), records[domain["USER_ZERO"]])
                self.assertEqual(client.recv(4), bytes(4))

    def test_setup_is_distinct_from_launch_and_lab(self):
        pack = domain["visual_client_request"]
        name = "dev.aether.visualprobes.CounterActivity"
        component = len(name).to_bytes(2, "big") + name.encode()
        self.assertEqual(pack(None, False), bytes(2))
        self.assertEqual(pack(name, False), component + b"\x01")
        self.assertEqual(pack(name, True), component + b"\x02")
        for invalid in ("", "a" * 513, "a\x00b", "ç"):
            with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                pack(invalid, False)

    def test_dead_client_cannot_request_unlock(self):
        from concurrent.futures import Future
        from io import BytesIO
        from types import SimpleNamespace
        logs = self.path.parent
        (logs / "installer.stdout").write_text("direct: signed component waiting for user\n")
        child = self.writer("pass")
        child.wait(timeout=2)
        server = SimpleNamespace(stdin=BytesIO())
        notice = Future()
        notice.set_result(None)
        with self.assertRaisesRegex(RuntimeError, "exited before unlock"):
            domain["complete_installer"](child, logs, ("unused", "probe", "hash"), "direct",
                                         notice, server, False, False)
        self.assertEqual(server.stdin.getvalue(), b"")

    def test_storage_handler_before_global_completion(self):
        trace = self.path.with_name("managed.stderr")
        alarms = "".join(f"timerfd_create({i}) failed: Operation not permitted\n" for i in (8, 9))
        stage = domain["STORAGE_DISPATCH"] + " 0ms\n"
        boundary = "D SystemServerTiming: UpdateWatchdogTimeout"
        end = domain["SERVICES_END"]
        for data in (alarms, stage, alarms + "Failed to open alarm driver\n" + stage,
                     alarms + stage, alarms + 'Exception in thread "main" failure\n' + stage):
            trace.write_text(data)
            child = self.writer("pass")
            child.wait(timeout=2)
            if data == alarms + stage:
                domain["await_storage_dispatch"](child, self.path.parent)
            else:
                with self.assertRaises(RuntimeError):
                    domain["await_storage_dispatch"](child, self.path.parent)
        verify = domain["verify_service_evidence"]
        verify(alarms + stage + boundary + "\n" + end, boundary)
        for data in (alarms + stage, alarms + end, alarms + end + "\n" + boundary,
                     alarms + boundary + "\n" + end + " Failed to open alarm driver"):
            with self.assertRaises(RuntimeError):
                verify(data, boundary)

    def test_identity_exact_live_no_follow(self):
        with self.assertRaises(OSError):
            read(self.path)
        for value in ("1000 1000 644 label", "1000 1000 644 label ", "changed"):
            subprocess.run(["/usr/bin/xattr", "-w", "aether.android.inode", value, self.path], check=True)
            self.assertEqual(read(self.path), value.encode())
        link = self.path.with_name("alias")
        link.symlink_to(self.path)
        with self.assertRaises(OSError):
            read(link)
        with self.assertRaises(ValueError):
            read(str(self.path) + "\0suffix")


if __name__ == "__main__":
    unittest.main(verbosity=2)
