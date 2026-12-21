"""Offline checks on the public run profile. No Android process is needed."""
import contextlib
import ctypes
import json
import os
from pathlib import Path
from queue import Queue
import runpy
import socket
import struct
import tempfile
import unittest
from unittest.mock import Mock, patch

ROOT = Path(__file__).resolve().parents[2]
HOST = ROOT / "tools/android_session"


class Launch(unittest.TestCase):
    def test_optional_energy_in_owned_transition_samples(self):
        event = runpy.run_path(str(HOST / "session.py"))["activation_event"]
        for results, exited, expected_flavors, expected in (
                ([0], False, [6], {"energy_nj": 0, "start_ticks": 99}),
                ([-1, 0], False, [6, 2], {"start_ticks": 99}),
                ([-1, -1], False, [6, 2], {"errno": 22}),
                ([0], True, [6], {"unavailable": "exited during sample"})):
            calls = []
            returns = iter(results)
            host = Mock()

            def timebase(out):
                out._obj[:] = (125, 3)
                return 0

            def usage(pid, flavor, out):
                self.assertEqual(pid, 123)
                calls.append(flavor)
                value = next(returns)
                if value:
                    ctypes.set_errno(22)
                else:
                    out._obj[10] = 99
                return value

            host.mach_timebase_info.side_effect = timebase
            host.proc_pid_rusage.side_effect = usage
            host.proc_pidinfo.return_value = 0
            child = Mock(pid=123)
            child.poll.side_effect = [None, 0 if exited else None]
            with tempfile.TemporaryDirectory() as directory, patch.object(ctypes, "CDLL", return_value=host), \
                    patch.dict(os.environ, AETHER_TEST_ACTIVATION_TRACE="1"):
                event(Path(directory), "worker.fixture.started", child)
                row = json.loads((Path(directory) / "activation.jsonl").read_text())
            self.assertEqual(calls, expected_flavors)
            for key in ("energy_nj", "start_ticks", "errno", "unavailable"):
                self.assertEqual(row.get(key), expected.get(key))

    def test_volume_lease_rejects_changed_identity_and_inheritance(self):
        check = runpy.run_path(str(HOST / "session.py"), init_globals={"HOSTED": ("worker", "window")})["check_volume_lease"]
        with tempfile.TemporaryDirectory() as directory, contextlib.ExitStack() as stack:
            root = Path(directory) / "volume"
            data = root / "data"
            data.mkdir(parents=True)
            fd = os.open(root, os.O_DIRECTORY | os.O_RDONLY)
            stack.callback(os.close, fd)
            lease = fd, data.stat().st_dev, data.stat().st_ino
            check(root, lease)
            os.set_inheritable(fd, True)
            with self.assertRaises(RuntimeError):
                check(root, lease)
            os.set_inheritable(fd, False)
            data.rename(root / "old")
            data.symlink_to(root / "old")
            with self.assertRaises(RuntimeError):
                check(root, lease)
            data.unlink()
            data.mkdir()
            with self.assertRaises(RuntimeError):
                check(root, lease)
            root.rename(root.with_name("before"))
            root.symlink_to(root.with_name("before"))
            with self.assertRaises(RuntimeError):
                check(root, lease)

    def test_cache_receipt_is_bounded_and_precedes_pid(self):
        session = runpy.run_path(str(HOST / "session.py"), init_globals={"HOSTED": ("worker", "window")})
        receive = session["package_cache_decision"]
        with tempfile.TemporaryDirectory() as directory:
            for frame in (b"", bytes([1]), bytes([5, 0]), bytes([0, 3])):
                with contextlib.ExitStack() as stack:
                    tx, rx = [stack.enter_context(s) for s in socket.socketpair()]
                    tx.sendall(frame)
                    tx.shutdown(socket.SHUT_WR)
                    with self.assertRaises(RuntimeError):
                        receive(rx, Path(directory))
            for status in range(3):
                with contextlib.ExitStack() as stack:
                    tx, rx = [stack.enter_context(s) for s in socket.socketpair()]
                    tx.sendall(bytes([4, status]) + b"next")
                    self.assertEqual(receive(rx, Path(directory)), status == 2)
                    self.assertEqual(rx.recv(4), b"next")

    def test_app_script_is_an_absolute_regular_bounded_file(self):
        check = runpy.run_path(str(HOST / "hosted.py"))["app_script"]
        check(None)
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            script = root / "app.script"
            script.write_text("close\n")
            check(str(script))
            (root / "link.script").symlink_to(script)
            (root / "big.script").write_bytes(b"#" * 65537)
            for bad in ("app.script", str(root / "missing.script"), str(root / "link.script"),
                        str(root), str(root / "big.script")):
                with self.assertRaises(RuntimeError, msg=bad):
                    check(bad)

    def test_cleanup_retains_original_failure(self):
        summary = runpy.run_path(str(HOST / "hosted.py"))["failure_summary"]
        try:
            try:
                raise RuntimeError("first")
            finally:
                raise BrokenPipeError("cleanup")
        except BrokenPipeError as error:
            self.assertEqual(summary(error), "RuntimeError first -> BrokenPipeError cleanup")

    def test_no_test_script_loader_in_hosted_session(self):
        session = runpy.run_path(str(HOST / "session.py"), init_globals={"HOSTED": ("worker", "window")})
        self.assertNotIn("ARTIFACTS", session)
        with self.assertRaisesRegex(RuntimeError, "laboratory script unavailable"):
            session["lab_script"]("missing.py")

    def test_service_flags_are_fixed_before_request(self):
        session = runpy.run_path(str(HOST / "session.py"), init_globals={"HOSTED": ("worker", "window")})
        with contextlib.ExitStack() as stack:
            core, adapter = map(stack.enter_context, socket.socketpair())
            fd = adapter.fileno()
            with self.assertRaisesRegex(RuntimeError, "unexpected hosted service"):
                stack.enter_context(session["process"](["worker", "netd", str(fd)], [fd], None, "netd"))
            core.setblocking(False)
            with self.assertRaises(BlockingIOError):
                core.recv(1)

    def test_broker_refuses_mismatched_plan_before_grants(self):
        session = runpy.run_path(str(HOST / "session.py"), init_globals={"HOSTED": ("worker", "window")})
        with contextlib.ExitStack() as stack:
            core, adapter = map(stack.enter_context, socket.socketpair())
            core.sendall(b"0|system_server,servicemanager|lmkd\n")
            with self.assertRaisesRegex(RuntimeError, "unexpected hosted Binder roles"):
                session["hosted_domain"](("servicemanager", "system_server"), None, stack,
                                         adapter, (None, [(core, "lmkd")], None), core,
                                         core, None, None, None, None)
            core.setblocking(False)
            with self.assertRaises(BlockingIOError):
                core.recv(1)

    def test_disconnect_preserves_first_failure(self):
        session = runpy.run_path(str(HOST / "session.py"), init_globals={"HOSTED": ("worker", "window")})
        with contextlib.ExitStack() as stack:
            core, adapter = map(stack.enter_context, socket.socketpair())
            core.sendall(struct.pack("<i", 1))
            core.close()
            with tempfile.TemporaryDirectory() as logs:
                with self.assertRaisesRegex(RuntimeError, "original"):
                    with session["hosted_worker"](adapter, Path(logs), "manager"):
                        raise RuntimeError("original")
            self.assertEqual(adapter.fileno(), -1)

    def test_broker_rejects_partial_pid(self):
        session = runpy.run_path(str(HOST / "session.py"), init_globals={"HOSTED": ("worker", "window")})
        with contextlib.ExitStack() as stack:
            core, adapter = map(stack.enter_context, socket.socketpair())
            core.sendall(b"\x01")
            core.shutdown(socket.SHUT_WR)
            with self.assertRaisesRegex(RuntimeError, "incomplete Binder reply"):
                session["HostedWorker"](adapter)

    def test_one_broker_handoff_restores_observer(self):
        request = runpy.run_path(str(HOST / "hosted.py"))["broker_request"]
        with contextlib.ExitStack() as stack:
            core, adapter = map(stack.enter_context, socket.socketpair())
            server, client = map(stack.enter_context, socket.socketpair())
            observers = Queue()
            observers.put(adapter)
            acquire = request(observers)
            socket.send_fds(core, [b"\x01"], [client.fileno()])
            policy = stack.enter_context(acquire(b"P"))
            self.assertEqual(core.recv(1), b"P")
            self.assertFalse(policy.get_inheritable())
            client.close()
            policy.sendall(b"x")
            self.assertEqual(server.recv(1), b"x")
            self.assertIs(observers.get_nowait(), adapter)
            with self.assertRaisesRegex(RuntimeError, "already requested"):
                acquire(b"V")

    def test_missing_broker_retires_control(self):
        request = runpy.run_path(str(HOST / "hosted.py"))["broker_request"]
        with contextlib.ExitStack() as stack:
            core, adapter = map(stack.enter_context, socket.socketpair())
            observers = Queue()
            observers.put(adapter)
            acquire = request(observers)
            core.sendall(b"\x00")
            with self.assertRaisesRegex(RuntimeError, "missing private"):
                acquire(b"I")
            self.assertTrue(observers.empty())
            self.assertEqual(adapter.fileno(), -1)

    def test_profile(self):
        normal = runpy.run_path(str(HOST / "session.py"), init_globals={"HOSTED": ("worker", "window")})
        lab = runpy.run_path(str(ROOT / "tests/differential/binder-domain.py"))
        self.assertFalse(normal["LAB"])
        self.assertTrue(lab["LAB"])
        self.assertNotIn("LOCAL", normal)
        self.assertIn("LOCAL", lab)
        for key in ("HEALTH", "INSTALLD", "AUDIO", "NETD", "VOLD", "GATEKEEPER"):
            roles = normal[key + "_ROLES"]
            self.assertEqual(normal["owners"](roles), roles[:1])
            self.assertEqual(lab["owners"](roles), roles)
        for action in ("scheduler", "surface_compositor", "reference_properties", "parcels"):
            self.assertNotIn(action, normal)
            self.assertIn(action, lab)

    def test_visual_request_is_bound_to_private_channel(self):
        session = runpy.run_path(str(HOST / "session.py"))
        digest = next(k for k,v in session["VISUAL_FILES"].items() if v == "counter.apk")
        generation = bytes(range(16))
        for refused, interactive in ((9, False), (5, True)):
            with contextlib.ExitStack() as stack:
                core, adapter = map(stack.enter_context, socket.socketpair())
                core.sendall(generation + bytes([refused]))
                with self.assertRaises(RuntimeError):
                    session["VisualRequest"](adapter, digest, interactive)
        for selector, interactive in ((5, False), (9, True)):
            with contextlib.ExitStack() as stack:
                core, adapter = map(stack.enter_context, socket.socketpair())
                core.sendall(generation + bytes([selector]))
                plan = session["VisualRequest"](adapter, digest, interactive)
                self.assertEqual(plan.selector, bytes([selector]))
                self.assertEqual(core.recv(81), generation + digest.encode() + bytes([interactive]))
                self.assertFalse(plan.permits(digest))
                with self.assertRaises(RuntimeError):
                    plan.couple("wrong")
                core.sendall(bytes([3]))
                plan.couple(digest)
                self.assertEqual(core.recv(17), generation + bytes([selector]))
                self.assertTrue(plan.permits(digest))
                self.assertFalse(plan.permits("wrong"))
                self.assertEqual(plan.proof(2, 3, 5, 7, 11), generation + struct.pack("<5Q", 2, 3, 5, 7, 11))

    def test_lifecycle_lost_owner_or_rejected_receipt(self):
        from unittest.mock import Mock, patch
        session = runpy.run_path(str(HOST / "session.py"))
        plan = session["VisualRequest"]
        digest = next(iter(session["VISUAL_FILES"]))
        generation = bytes(range(16))
        with contextlib.ExitStack() as stack:
            core, adapter = map(stack.enter_context, socket.socketpair())
            core.sendall(generation + bytes([9]))
            request = plan(adapter, digest, True)
            app = Mock(pid=31)
            app.poll.return_value = None
            with self.assertRaises(RuntimeError):
                request.lifecycle(b"A", app, HOST)
            core.sendall(bytes([3]))
            request.couple(digest)
            core.settimeout(2)
            self.assertEqual(len(core.recv(98, socket.MSG_WAITALL)), 98)
            with patch.dict(plan.lifecycle.__globals__, activation_event=Mock()):
                core.sendall(b"A")
                request.lifecycle(b"A", app, HOST)
                self.assertEqual(core.recv(21), generation + struct.pack("<ci", b"A", 31))
                core.sendall(b"D")
                with self.assertRaises(RuntimeError):
                    request.lifecycle(b"F", app, HOST)
                with self.assertRaises(RuntimeError):
                    request.lost(app, HOST)
                app.poll.return_value = -9
                with self.assertRaises(RuntimeError):
                    request.lifecycle(b"D", app, HOST)
                self.assertEqual(core.recv(21), generation + struct.pack("<ci", b"F", 31))
                core.sendall(b"L")
                request.lost(app, HOST)
                self.assertEqual(core.recv(21), generation + struct.pack("<ci", b"L", 31))

    def test_installd_requires_core_registration_and_live_service(self):
        session = runpy.run_path(str(HOST / "session.py"))
        digest = next(iter(session["VISUAL_FILES"]))
        generation = bytes(range(16))
        for reply, status in ((b"I", None), (b"I", 0), (b"", None), (b"+", None)):
            with contextlib.ExitStack() as stack:
                core, adapter = map(stack.enter_context, socket.socketpair())
                core.sendall(generation + bytes([5]) + reply)
                core.shutdown(socket.SHUT_WR)
                request = session["VisualRequest"](adapter, digest, False)
                worker = type("Service", (), {"poll": lambda self: status})()
                if reply == b"I" and status is None:
                    request.register_installd(worker)
                else:
                    with self.assertRaises(RuntimeError):
                        request.register_installd(worker)
                self.assertEqual(adapter.gettimeout(), 5)
                self.assertEqual(core.recv(98, socket.MSG_WAITALL),
                                 generation + digest.encode() + bytes([0]) + generation + b"I")
                self.assertFalse(request.permits(digest))

    def test_boot_and_failed_dispatch_cannot_release_worker(self):
        session = runpy.run_path(str(HOST / "session.py"))
        digest = next(iter(session["VISUAL_FILES"]))
        for reply in (b"", bytes([1])):
            with contextlib.ExitStack() as stack:
                core, adapter = map(stack.enter_context, socket.socketpair())
                core.sendall(bytes(16) + bytes([5]) + reply)
                core.shutdown(socket.SHUT_WR)
                plan = session["VisualRequest"](adapter, digest, False)
                with self.assertRaisesRegex(RuntimeError, "refused dispatch"):
                    plan.couple(digest)
                self.assertFalse(plan.permits(digest))

    def test_visual_request_fails_closed(self):
        session = runpy.run_path(str(HOST / "session.py"))
        digest = next(iter(session["VISUAL_FILES"]))
        for data in (b"", bytes(15), bytes(16), bytes(16)+b"\x01", bytes(16)+b"\x05"):
            with contextlib.ExitStack() as stack:
                core, adapter = map(stack.enter_context, socket.socketpair())
                core.sendall(data)
                core.shutdown(socket.SHUT_WR)
                with self.assertRaises(RuntimeError):
                    session["VisualRequest"](adapter, digest, True)

    def test_catalog_requires_the_exact_admitted_tuple(self):
        session = runpy.run_path(str(HOST / "session.py"))
        pins = session["VISUAL_ROOT"] / "verified.lock"
        for row in pins.read_text().splitlines():
            digest, name, signer, package, version, component = row.split()
            self.assertEqual(session["VISUAL_FILES"][digest], name)
            self.assertEqual(version, "1")
            payload = " ".join([digest, signer, package, component]).encode()
            header = len(payload).to_bytes(2, "big")
            def resolve(frame, reader="read_catalog"):
                with contextlib.ExitStack() as stack:
                    core, worker = map(stack.enter_context, socket.socketpair())
                    core.sendall(frame)
                    core.shutdown(socket.SHUT_WR)
                    return session[reader](worker, digest)
            self.assertEqual(resolve(header + payload), (signer, component, package))
            self.assertEqual(resolve(header + payload, "prepared_catalog"), (signer, component, package))
            with self.assertRaises(ValueError):
                resolve(header + payload + bytes(16), "prepared_catalog")
            for bad in (b"", b"\xff\xff", header + payload[:-1]):
                with self.assertRaises(ValueError):
                    resolve(bad)
            for token in (digest, signer, package, component):
                tampered = payload.replace(token.encode(), b"z"*len(token))
                with self.assertRaises(ValueError):
                    resolve(header + tampered)

    def test_core_catalog_record_names_the_package_once(self):
        rows = [r.split() for r in (HOST.parents[1] / "tests/fixtures/visual-probes/verified.lock").read_text().splitlines()]
        (digest, _, _, package, _, _), (other, *_) = rows[0], rows[1]
        hosted = {"HOSTED": ("worker", "window")}
        session = runpy.run_path(str(HOST / "session.py"), init_globals=hosted)
        derived = session["installed_package"]((None, digest))
        self.assertEqual(derived, package)
        with self.assertRaises(RuntimeError):
            session["pin_catalog"]("0" * 64, package)
        session["pin_catalog"](digest, "dev.aether.probes.fromcore")
        # The pinned record, not the fixture table, names the package.
        self.assertEqual(session["installed_package"]((None, digest)), "dev.aether.probes.fromcore")
        for activity in ((None, other), None):
            with self.assertRaises(RuntimeError):
                session["installed_package"](activity)
        with self.assertRaises(RuntimeError):
            session["pin_catalog"](digest, package)
        lab = runpy.run_path(str(HOST / "session.py"))
        with self.assertRaises(RuntimeError):
            lab["pin_catalog"](digest, package)
        self.assertEqual(lab["installed_package"]((None, digest)), package)

    def test_catalog_reader_by_mode(self):
        from types import SimpleNamespace as Args
        digest = (HOST.parents[1] / "tests/fixtures/visual-probes/verified.lock").read_text().split()[0]
        def mode(**kw):
            base = dict(install_activity=["apk", digest], launch_activity=None, prepare_user=False,
                        reopen_users=False, launch_mode="hosted")
            base.update(kw)
            return Args(**base)
        hosted = runpy.run_path(str(HOST / "session.py"), init_globals={"HOSTED": ("worker", "window")})
        reader = hosted["catalog_reader"]
        self.assertEqual(reader(mode(), False), "prepared")
        self.assertEqual(reader(mode(prepare_user=True, reopen_users=True, launch_mode="direct"), False), "prepared")
        launch = mode(launch_activity=["apk", digest], reopen_users=True, launch_mode="direct")
        self.assertEqual(reader(launch, True), "admission")
        self.assertEqual(reader(launch, False), "verify")
        self.assertEqual(reader(mode(install_activity=["apk", "0" * 64]), False), "verify")
        lab = runpy.run_path(str(HOST / "session.py"))["catalog_reader"]
        for args, core in ((mode(), False), (launch, True)):
            self.assertEqual(lab(args, core), "verify")

    # Category and retention cases moved with their implementation to diagnostics.rs.


if __name__ == "__main__":
    unittest.main()
