"""Exercise the session verdicts offline and the Darwin commit observer locally."""
import hashlib
import json
from pathlib import Path
import runpy
import socket
import sys
import struct
import time
from contextlib import ExitStack
from unittest.mock import Mock
import tempfile
import unittest
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
check = runpy.run_path(str(HERE / "activity-shutdown.py"))["check"]
domain = runpy.run_path(str(HERE / "binder-domain.py"))


def trace(run):
    return HERE.parents[1] / f"tasks/evidencias/030-activation-{run}.jsonl"


# Independent legacy oracle, never loaded by the application.
class InstallReceipt:
    """One installed launch per private socket, under the environment lock."""
    def __init__(self, stack, volume, package):
        self.channel, self.sender = [stack.enter_context(end) for end in socket.socketpair()]
        self.package = package
        self.volume = volume
        self.worker = None
        self.used = False

    def read(self, size, timeout):
        deadline = time.monotonic() + timeout
        data = bytearray()
        while len(data) < size:
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise TimeoutError("incomplete installd receipt")
            self.channel.settimeout(remaining)
            part = self.channel.recv(size - len(data))
            if not part:
                break
            data.extend(part)
        return data

    def registered(self, worker):
        self.sender.close()
        info = self.volume.lstat()
        self.identity = (info.st_dev, info.st_ino)
        if (self.read(20, 12) != struct.pack("<4sQQ", b"ICE1", *self.identity)
                or worker.poll() is not None):
            raise RuntimeError("unverified installd registration or CE volume")
        self.worker = worker

    def consume(self, package, uid, directory, device):
        if self.used or self.worker is None:
            return False
        self.used = True
        with self.channel:
            expected = struct.pack("<4siiQQ", b"APP1", uid, 35,
                                   directory.lstat().st_ino, device.lstat().st_ino) + package.encode()
            # createAppData precedes spawn. Require a single record followed by EOF.
            record = self.read(len(expected) + 1, 1)
            info = self.volume.lstat()
            return (record == expected and package == self.package
                    and (info.st_dev, info.st_ino) == self.identity
                    and self.worker.poll() is None)


class ReceiptTest(unittest.TestCase):
    def setUp(self):
        self.scope = ExitStack()
        self.addCleanup(self.scope.close)
        self.root = Path(self.scope.enter_context(tempfile.TemporaryDirectory()))
        self.ce, self.de = self.root / "ce", self.root / "de"
        self.ce.mkdir()
        self.de.mkdir()
        self.worker = Mock()
        self.worker.poll.return_value = None
        info = self.root.stat()
        self.ready = struct.pack("<4sQQ", b"ICE1", info.st_dev, info.st_ino)
        self.app = struct.pack("<4siiQQ", b"APP1", 10009, 35, self.ce.stat().st_ino,
                               self.de.stat().st_ino) + b"dev.example"

    def channel(self, data, ready=None):
        receipt = InstallReceipt(self.scope, self.root, "dev.example")
        receipt.sender.sendall((self.ready if ready is None else ready) + data)
        receipt.registered(self.worker)
        return receipt

    def consume(self, receipt):
        return receipt.consume("dev.example", 10009, self.ce, self.de)

    def test_single_use(self):
        receipt = self.channel(self.app)
        self.assertTrue(self.consume(receipt))
        self.assertFalse(self.consume(receipt))

    def test_incomplete_or_wrong_volume(self):
        for data in (b"", self.ready[:-1], b"ICE1" + bytes(16)):
            with self.subTest(data=data), self.assertRaises(RuntimeError):
                self.channel(b"", data)

    def test_silence_has_deadline(self):
        receipt = InstallReceipt(self.scope, self.root, "dev.example")
        with self.assertRaises(TimeoutError):
            receipt.read(1, 0.01)

    def test_log_is_not_a_grant(self):
        (self.root / "installd.stdout").write_text("installd: internal CE layout verified for user 0\n")
        for data in (b"", self.app[:-1], self.app * 2, self.app[:-1] + b"x"):
            with self.subTest(data=data):
                self.assertFalse(self.consume(self.channel(data)))
        for offset in (0, 4, 8, 12, 20):
            data = bytearray(self.app)
            data[offset] ^= 1
            with self.subTest(offset=offset):
                self.assertFalse(self.consume(self.channel(data)))

    def test_dead_owner_or_replaced_directory(self):
        receipt = self.channel(self.app)
        self.worker.poll.return_value = 1
        self.assertFalse(self.consume(receipt))
        self.worker.poll.return_value = None
        receipt = self.channel(self.app)
        self.ce.rename(self.root / "old")
        self.ce.mkdir()
        self.assertFalse(self.consume(receipt))


class ShutdownTest(unittest.TestCase):
    def test_uncaught_timer_failure_invalidates_complete_lifecycle(self):
        events = (HERE.parent / "fixtures/activity-probe/events.expected").read_text().splitlines()
        output = "".join(f"12-15 12:00 42 42 I AetherActivityProbe: {event}\n" for event in events)
        verify = domain["verify_activity_exit"]
        verify(output, 42)
        for error in ('Exception in thread "SurfaceSyncGroupTimer" java.lang.SecurityException',
                      "E AndroidRuntime: FATAL EXCEPTION: main", output):
            with self.assertRaises(RuntimeError):
                verify(output + error, 42)

    def test_profiles(self):
        check(trace("54c71b8c"), "normal")
        check(trace("2ca288d7"), "normal", True)
        check(trace("8e3d2174"), "locked", True)
        check(trace("3f34423f"), "partial", True)
        check(trace("767017ee"), "timeout", True)
        with self.assertRaises(ValueError):
            check(trace("2ca288d7"), "normal")
        with self.assertRaises(ValueError):
            check(trace("8e3d2174"), "normal", True)

    def test_direct_rejects_home_and_missing_request(self):
        evidence = HERE.parents[1] / "tasks/evidencias/130-lab/direct-activation.jsonl"
        check(evidence, "normal", True, "direct")
        rows = [json.loads(line) for line in evidence.read_text().splitlines()]
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "trace"
            for name in ("home.spawn", "allocator.ready", "worker.home-probe.started",
                         "session.stop.requested", "activity.authorized", "zygote.boot_completed"):
                changed = [r for r in rows if r["event"] != name]
                if len(changed) == len(rows):
                    changed.append(dict(rows[-1], event=name))
                path.write_text("".join(json.dumps(r)+"\n" for r in changed))
                with self.assertRaises((KeyError, ValueError)):
                    check(path, "normal", True, "direct")
            path.write_text("".join(json.dumps(r)+"\n" for r in rows if r["event"] != "direct.request"))
            with self.assertRaises(ValueError):
                check(path, "normal", True, "direct")

    def test_late_reset_never_counts_as_normal_even_with_all_callbacks(self):
        check(trace("386d3104"), "reset", True, "direct")
        with self.assertRaises(ValueError):
            check(trace("386d3104"), "restore", True, "direct")
        check(trace("37166de3"), "normal", True, "direct")
        for run, wrong in (("386d3104", "normal"), ("37166de3", "reset")):
            with self.assertRaises(ValueError):
                check(trace(run), wrong, True, "direct")
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "control"
            rows = trace("386d3104").read_text().splitlines()
            for event in ("storage.admitted", "storage.revoked", "storage.reset.reaped"):
                path.write_text("\n".join(row for row in rows if json.loads(row)["event"] != event))
                with self.assertRaises(ValueError):
                    check(path, "reset", True, "direct")

    def test_storage_admission_is_local_single_use_and_live(self):
        consume = domain["consume_storage"]
        for payload, revoked in [(b"", False), (bytes([1]), True), (bytes([2]), False),
                                 (bytes([1, 1]), False), (bytes([1]), False)]:
            source, sink = socket.socketpair()
            with source, sink:
                source.sendall(payload)
                if revoked:
                    source.close()
                self.assertEqual(consume(sink), payload == bytes([1]) and not revoked)
                self.assertFalse(consume(sink))

    def test_storage_barrier_cannot_drive_home_or_skip_server_checks(self):
        check_server = domain["check_server_evidence"]
        lines = ["headless: storage handler ready with vold",
                 "headless: firewall RUN allowed DENIED blocked uid=10009",
                 "headless: display 0 trusted public access=10009 1080x2400 420dpi resources",
                 "headless: main idle, phase 600, no resumed activity"]
        check_server(lines[0], False)
        check_server("\n".join(lines), True)
        with self.assertRaises(RuntimeError):
            check_server("\n".join(lines), False)
        for i in range(len(lines)):
            with self.assertRaises(RuntimeError):
                check_server("\n".join(lines[:i] + lines[i+1:]), True)

    def test_install_range_check_cannot_accept_partial_or_reordered_reads(self):
        verify = domain["check_audio_ranges"]
        initial = ["audio: voice route has no admitted output"]
        for group in (3, 1, 13, 5, 6, 4, 8, 2, 7, 11, 12, 14):
            initial.extend(f"audio: group={group} maximum={flag} index=-1" for flag in ("true", "false"))
        after = []
        for group, high, low in ((2, 7, 1), (11, 7, 0), (7, 15, 0), (14, 5, 1), (1, 15, 1)):
            after.extend([f"audio: group={group} maximum=true index={high}",
                          f"audio: group={group} maximum=false index={low}"])
        verify("\n".join(initial), False, True)
        verify("\n".join(initial + after), False, True)
        with self.assertRaises(RuntimeError):
            verify("\n".join(initial), True, True)
        for bad in (after[:-1], after[::-1], after + after):
            with self.assertRaises(RuntimeError):
                verify("\n".join(initial + bad), False, True)

    def test_direct_storage_requires_order_and_listener_death(self):
        check_order = domain["direct_storage_order"]
        phase = "SystemServiceManager: Starting phase 1000"
        reset = "StorageManagerService: Reset vold"
        unlock = "ActivityManager: Started unlocking user 0"
        history = ("vold: reset user inventory, no volumes\nvold: added user 0 serial=0\n"
                   "vold: prepareUserStorage internal CE user 0, layout verified\nvold: listener died")
        self.assertTrue(check_order(phase + reset + unlock, history))
        replay = ("vold: application storage retired before replay", *history.splitlines()[:2],
                  "vold: emulated;0 created unmounted", "vold: started user 0",
                  "vold: restored user 0 after keyguard replay")
        server = phase + reset + unlock + reset + "Ignoring volume emulated;0 because user 0 does not support external storage."
        full = history.replace("vold: listener died", "\n".join((*replay, "vold: listener died")))
        self.assertTrue(check_order(server, full, True))
        self.assertFalse(check_order(server, full))
        for marker in replay:
            self.assertFalse(check_order(server, full.replace(marker, "", 1), True))
        self.assertFalse(check_order(server, full + history.splitlines()[2], True))
        for invalid in (phase + unlock + reset, phase + reset + reset + unlock,
                        phase + reset + unlock + "UNLOCK_USER lost from vold reset"):
            self.assertFalse(check_order(invalid, history))
        self.assertFalse(check_order(phase + reset + unlock, history.splitlines()[0]))
        self.assertFalse(check_order(phase + reset + unlock, history + "vold: rejected"))

    def test_incomplete_or_reordered(self):
        rows = [json.loads(line) for line in trace("2ca288d7").read_text().splitlines()]
        by_name = {row["event"]: row for row in rows}
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "trace"

            def reject(samples):
                path.write_text("".join(json.dumps(row) + "\n" for row in samples))
                with self.assertRaises(ValueError):
                    check(path, "normal", True)

            for name in ("user.login.committed", "activity.destroy.observed",
                         "zygote.boot_completed", "session.readiness.withdrawn"):
                reject([row for row in rows if row["event"] != name])
            by_name["home.authorized"]["monotonic_ns"] = by_name["home.spawn"]["monotonic_ns"] + 1
            reject(rows)

    def test_direct_windows_reject_animator_and_layout_failures(self):
        check_windows = domain["check_direct_windows"]
        check_windows("WindowManager: No home screen found", "")
        with self.assertRaises(RuntimeError):
            check_windows("", "surfaceflinger: completion delivery failed")
        for failure in ('Exception in thread "android.anim" java.lang.IllegalStateException',
                        'E WindowManager: Unhandled exception while laying out windows'):
            with self.assertRaises(RuntimeError):
                check_windows(failure, "")

    def test_drain_needs_live_acknowledgement(self):
        from unittest.mock import Mock
        drain = domain["drain_packages"]
        for status, error in ((None, None), (0, None), (None, RuntimeError("missing ack"))):
            server, marker, event = Mock(), Mock(side_effect=error), Mock()
            server.poll.return_value = status
            with patch.dict(drain.__globals__, await_line=marker, activation_event=event):
                if status is None and error is None:
                    drain(server, HERE)
                    event.assert_called_once_with(HERE, "package.drained")
                else:
                    with self.assertRaises(RuntimeError):
                        drain(server, HERE)
                    event.assert_not_called()
            server.stdin.write.assert_called_once_with(b"P")
            server.stdin.flush.assert_called_once_with()
            marker.assert_called_once_with(server, HERE / "managed.stdout",
                                           "headless: package queue drained", 10, suffix=True)

    def test_interrupted_package_commit(self):
        ready = domain["package_commit_complete"]
        records = {p + suffix: ("new", 1, mode)
                   for p, mode in domain["PACKAGE_RECORDS"].items()
                   for suffix in ("", ".reservecopy")}
        self.assertTrue(ready(records))
        for path in domain["PACKAGE_RECORDS"]:
            backup = path.removesuffix(".xml") + "-backup.xml"
            self.assertFalse(ready(records | {backup: ("old", 2, 0o660)}))
            self.assertFalse(ready(records | {path: ("old", 2, 0o660)}))
            self.assertFalse(ready(records | {path: ("new", 1, 0o600)}))
            for missing in (path, path + ".reservecopy"):
                self.assertFalse(ready({p: v for p, v in records.items() if p != missing}))

    @unittest.skipUnless(sys.platform == "darwin", "requires Darwin kqueue")
    def test_commit_after_registration(self):
        wait = domain["await_user_commit"]
        user = domain["USER_ZERO"]
        old, new = ("old", 1, 384), ("new", 2, 384)
        with tempfile.TemporaryDirectory() as folder:
            store = Path(folder)
            anchor = store / "anchor"
            anchor.mkdir()
            head = anchor / "head"
            head.touch()

            def publish(_):
                if head.stat().st_size == 0:
                    pending = anchor / "pending"
                    pending.write_bytes(b"1")
                    pending.replace(head)
                    return {user: old, user + ".reservecopy": old}
                return {user: new, user + ".reservecopy": new}

            with patch.dict(wait.__globals__, sealed_inventory=publish, activation_event=lambda *_: None):
                wait(store, old, store)
            for state in ({user: new}, {user: new, user + ".reservecopy": old},
                          {user: new, user + ".reservecopy": new, user + ".backup": old},
                          {user: old, user + ".reservecopy": old}):
                with patch.dict(wait.__globals__, sealed_inventory=lambda _: state):
                    with self.assertRaises(RuntimeError):
                        wait(store, old, store, timeout=0.01)

    def test_installation_waits_for_the_foreground_write_of_the_user(self):
        wait = domain["await_user_commit"]
        user = domain["USER_ZERO"]
        with tempfile.TemporaryDirectory() as folder:
            store = Path(folder)
            (store / "anchor").mkdir()
            (store / "anchor/head").touch()
            (store / "objects").mkdir()

            def record(entered):
                data = b"ABX\0lastEnteredForeground" + entered.to_bytes(8, "big") + b"o"
                digest = hashlib.sha256(data).hexdigest()
                (store / "objects" / ("b-" + digest)).write_bytes(data)
                return digest, entered + 1, 0o771

            created, first, second = record(0), record(1797871183968), record(1797871190000)
            sealed = lambda entry, **extra: {user: entry, user + ".reservecopy": entry, **extra}

            def check(state, entered):
                with patch.dict(wait.__globals__, sealed_inventory=lambda _: state, activation_event=lambda *_: None):
                    wait(store, None, store, timeout=0.01, entered=entered)

            check(sealed(first), 0)
            check(sealed(second), 1797871183968)
            # Not written yet, written by an earlier session, and in progress:
            # the last one is what a fast installation left behind.
            for state, entered in ((sealed(created), 0), (sealed(first), 1797871183968), ({}, 0),
                                   ({user + ".backup": created, user + ".reservecopy": created}, 0),
                                   (sealed(first, **{user + ".backup": created}), 0),
                                   ({user: first, user + ".reservecopy": created}, 0)):
                with self.assertRaises(RuntimeError):
                    check(state, entered)


if __name__ == "__main__":
    unittest.main()
