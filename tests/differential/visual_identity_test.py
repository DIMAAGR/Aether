"""Admission checks for the SDK-built visual fixtures, without booting Android."""
import csv
import os
import socket
import subprocess
import sys
from contextlib import ExitStack
import struct
from threading import Timer
from types import SimpleNamespace
from pathlib import Path
import runpy
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
LAB = ROOT / "target/differential/visual-probes/ref-m05-close4"
DOMAIN = runpy.run_path(str(HERE / "binder-domain.py"))
PINS = DOMAIN["FIXTURE_FILES"]  # the signed SDK fixtures, rebuilt from source


class VisualIdentity(unittest.TestCase):
    def test_initial_schedule_default(self):
        validate = runpy.run_path(str(HERE / "secure-settings.py"))["validate_schedule_default"]
        name = b"snoozed_schedule_condition_provider"
        log = ("ConditionProviders.SCP: notifyCondition condition://android/schedule?"
               "days=1 STATE_FALSE reason=!meetsSchedule")
        fields = {b"name": (2, name), b"id": (2, b"82"), b"package": (2, b"android"),
                  b"value": (2, b""), b"defaultValue": (2, b""), b"defaultSysSet": (12, b"")}
        current = {name: fields}
        self.assertEqual(validate({}, current, log), name)
        self.assertIsNone(validate(current, current, log))
        self.assertIsNone(validate({}, {}, ""))
        for patch in ({b"value": (2, b"x")}, {b"package": (2, b"shell")},
                      {b"id": (2, b"")}, {b"defaultSysSet": (13, b"")}, {b"extra": (2, b"")}):
            with self.subTest(patch=patch), self.assertRaises(ValueError):
                validate({}, {name: fields | patch}, log)
        with self.assertRaises(ValueError):
            validate({}, current, "")
        with self.assertRaises(ValueError):
            validate({}, current | {b"other": {b"id": fields[b"id"]}}, log)

    def test_recovery_only_allows_new_provider_default(self):
        verify = runpy.run_path(str(HERE / "secure-settings.py"))["validate_recovery_records"]
        name = b"snoozed_schedule_condition_provider"
        log = ("ConditionProviders.SCP: notifyCondition condition://android/schedule?"
               "days=1 STATE_FALSE reason=!meetsSchedule")
        before = {b"android_id": {b"id": (2, b"1")}, b"accessibility_enabled": {b"id": (2, b"2")}}
        record = {b"name": (2, name), b"id": (2, b"3"), b"package": (2, b"android"),
                  b"value": (2, b""), b"defaultValue": (2, b""), b"defaultSysSet": (12, b"")}
        current = before | {name: record}
        verify(before, before, "")
        verify(before, current, log)
        verify(current, current, "")
        for a, b, trace in [(before, current, ""), (before, current | {b"extra": {}}, log),
                            (before, current | {b"android_id": {}}, log),
                            (current, before, log),
                            (current, current | {name: record | {b"id": (2, b"4")}}, log),
                            (before, current | {name: record | {b"value": (2, b"x")}}, log)]:
            with self.assertRaises(ValueError):
                verify(a, b, trace)

    def test_interrupted_assistant_migration_requires_exact_proof(self):
        verify = runpy.run_path(str(HERE / "secure-settings.py"))["validate_recovery_records"]
        name = b"nas_settings_updated"
        before = {b"android_id": {b"id": (2, b"1")}, b"accessibility_enabled": {b"id": (2, b"2")}}
        marker = {b"name": (2, name), b"id": (2, b"3"), b"package": (2, b"android"),
                  b"value": (2, b"1"), b"defaultValue": (2, b"1"), b"defaultSysSet": (12, b"")}
        current = before | {name: marker}
        tag = "NotificationManagerService$NotificationAssistants: "
        read = "12-16 23:56:39.962 10 10 I " + tag + "Read notification assistant permissions from xml\n"
        approve = "12-16 23:56:39.966 10 10 D " + tag + "Approving default notification assistant for user 0"
        proof = read + approve
        verify(before, current, proof)
        verify(current, current, "")
        for trace in ("", read, approve, approve + "\n" + read, read + approve.replace("user 0", "user 1"),
                      read + approve.replace("10 10", "11 10"), read + approve.replace("10 10", "10 11")):
            self.assertRaises(ValueError, verify, before, current, trace)
        for patch in ({b"id": (2, b"1")}, {b"id": (2, b"x")}, {b"package": (2, b"other")},
                      {b"value": (2, b"0")}, {b"defaultValue": (2, b"0")}, {b"extra": (2, b"")}):
            self.assertRaises(ValueError, verify, before, current | {name: marker | patch}, proof)
        self.assertRaises(ValueError, verify, before, current | {b"enabled_notification_assistant": {}}, proof)
        self.assertRaises(ValueError, verify, current, before, proof)
        self.assertRaises(ValueError, verify, current, current | {name: marker | {b"id": (2, b"4")}}, proof)

    def test_frame_history(self):
        correlate = runpy.run_path(str(HERE / "visual_frames.py"))["correlate"]
        lines = [
            "surfaceflinger: queued layer=9 number=1 id=4294967297",
            "surfaceflinger: visible package=app pid=1 layer=9 frame=1",
            "surfaceflinger: presented layer=9 frame=1 buffer=4294967297 previous=None",
        ]
        ack = "presented=1 time=1.1"
        self.assertEqual(correlate(lines, ack, "app", 1)["frames"], 1)
        for index, old, new in [(0, "4294967297", "8589934593"), (1, "pid=1", "pid=2"),
                                (1, "app", "peer"), (2, "layer=9", "layer=8"),
                                (2, "None", "Some((1, 1))")]:
            changed = lines.copy()
            changed[index] = changed[index].replace(old, new)
            with self.subTest(new=new), self.assertRaises(ValueError):
                correlate(changed, ack, "app", 1)
        for missing in ("", ack + "\n" + ack):
            with self.assertRaises(ValueError):
                correlate(lines, missing, "app", 1)

    def test_superseded_frames_are_released_only_behind_the_offered_front(self):
        correlate = runpy.run_path(str(HERE / "visual_frames.py"))["correlate"]
        a, b, c = 4294967297, 4294967298, 4294967299
        lines = [
            f"surfaceflinger: queued layer=9 number=1 id={a}",
            "surfaceflinger: visible package=app pid=1 layer=9 frame=1",
            f"surfaceflinger: queued layer=9 number=2 id={b}",
            f"surfaceflinger: dropped layer=9 frame=2 buffer={b} superseded=3",
            f"surfaceflinger: queued layer=9 number=3 id={c}",
            f"surfaceflinger: presented layer=9 frame=1 buffer={a} previous=None",
            "surfaceflinger: visible package=app pid=1 layer=9 frame=3",
            f"surfaceflinger: presented layer=9 frame=3 buffer={c} previous=Some(({a}, 1))",
        ]
        ack = "presented=1 time=1.1\npresented=3 time=1.2"
        result = correlate(lines, ack, "app", 1)
        self.assertEqual((result["frames"], result["dropped"]), (2, 1))
        for index, line in [
            (3, f"surfaceflinger: dropped layer=9 frame=1 buffer={a} superseded=3"),
            (3, f"surfaceflinger: dropped layer=9 frame=2 buffer={b} superseded=4"),
            (3, f"surfaceflinger: dropped layer=9 frame=2 buffer={c} superseded=3"),
            (3, f"surfaceflinger: dropped layer=8 frame=2 buffer={b} superseded=3"),
            (7, f"surfaceflinger: presented layer=9 frame=2 buffer={b} previous=Some(({a}, 1))"),
        ]:
            changed = lines.copy()
            changed[index] = line
            with self.subTest(line=line), self.assertRaises(ValueError):
                correlate(changed, ack, "app", 1)
        with self.assertRaises(ValueError):
            correlate(lines[:4] + lines[5:6], "presented=1 time=1.1", "app", 1)

    def test_displayed_buffer_is_released_once_at_its_successor_latch(self):
        correlate = runpy.run_path(str(HERE / "visual_frames.py"))["correlate"]
        a, b = 4294967297, 4294967298
        lines = [
            f"surfaceflinger: queued layer=9 number=1 id={a}",
            "surfaceflinger: visible package=app pid=1 layer=9 frame=1",
            f"surfaceflinger: presented layer=9 frame=1 buffer={a} previous=None",
            f"surfaceflinger: queued layer=9 number=2 id={b}",
            "surfaceflinger: visible package=app pid=1 layer=9 frame=2",
            f"surfaceflinger: released layer=9 frame=1 buffer={a} latched=2",
            f"surfaceflinger: queued layer=9 number=3 id={a}",
            f"surfaceflinger: presented layer=9 frame=2 buffer={b} previous=Some(({a}, 1))",
            "surfaceflinger: visible package=app pid=1 layer=9 frame=3",
            f"surfaceflinger: released layer=9 frame=2 buffer={b} latched=3",
            f"surfaceflinger: presented layer=9 frame=3 buffer={a} previous=Some(({b}, 2))",
        ]
        ack = "presented=1 time=1.1\npresented=2 time=1.2\npresented=3 time=1.3"
        self.assertEqual(correlate(lines, ack, "app", 1)["released"], 2)
        for index, line in [
            (5, f"surfaceflinger: released layer=9 frame=2 buffer={b} latched=2"),
            (5, f"surfaceflinger: released layer=9 frame=1 buffer={a} latched=3"),
            (5, f"surfaceflinger: released layer=8 frame=1 buffer={a} latched=2"),
            (9, f"surfaceflinger: released layer=9 frame=1 buffer={a} latched=3"),
        ]:
            changed = lines.copy()
            changed[index] = line
            with self.subTest(line=line), self.assertRaises(ValueError):
                correlate(changed, ack, "app", 1)
        twice = lines[:6] + [lines[5]] + lines[6:]
        early = lines[:4] + [lines[5], lines[4]] + lines[6:]
        for changed in (twice, early):
            with self.assertRaises(ValueError):
                correlate(changed, ack, "app", 1)

    def test_popup_requires_own_producer_and_owner(self):
        correlate = runpy.run_path(str(HERE / "visual_frames.py"))["correlate"]
        package = "dev.aether.probes.input"
        lines = [
            "surfaceflinger: queued layer=9 number=1 id=4294967297",
            f"surfaceflinger: visible package={package} pid=1 layer=9 frame=1",
            "surfaceflinger: presented layer=9 frame=1 buffer=4294967297 previous=None",
            'surfaceflinger: created layer "PopupWindow:abc#10" parent=Some(8) flags=0x1 metadata=3',
            "surfaceflinger: drawing layer=10 changes=0x1 producer=1 bytes=Some(8) permitted=true",
            "surfaceflinger: queued layer=10 number=1 id=4294967298",
            "surfaceflinger: acknowledged update=1 listener=1 layer=10 owner=1 config=4",
        ]
        ack = "presented=1 time=1.1"
        result = correlate(lines, ack, package, 1)
        self.assertEqual((result["frames"], result["auxiliary_queued_unpresented"]), (1, 1))
        presented = lines + ["surfaceflinger: panel presented layer=10 frame=1 buffer=4294967298 previous=None serial=1"]
        receipt = ack + "\npanel receipt=1 alpha=0.5 time=1.2"
        self.assertEqual(correlate(presented, receipt, package, 1)["panel_frames"], 1)
        for bad in (ack, receipt.replace("alpha=0.5", "alpha=0"), receipt.replace("receipt=1", "receipt=2")):
            with self.assertRaises(ValueError):
                correlate(presented, bad, package, 1)
        for old, new in [("owner=1", "owner=2"), ("producer=1", "producer=2"),
                         ("4294967298", "8589934594"), ("PopupWindow", "Other")]:
            with self.subTest(old=old), self.assertRaises(ValueError):
                correlate([line.replace(old, new) for line in lines], ack, package, 1)
        with self.assertRaises(ValueError):
            correlate(lines[:-1], ack, package, 1)

    def test_reference_packages(self):
        with (ROOT / "tasks/evidencias/069-referencia.tsv").open() as stream:
            entries = list(csv.DictReader(stream, delimiter="\t"))
        # Four fixtures with an Android reference control, plus the host-only
        # isolation probe (AET-149) and the media probe (AET-153), whose
        # reference run is still pending.
        reference = {"hello.apk", "counter.apk", "input.apk", "layout.apk"}
        self.assertEqual(set(PINS.values()), reference | {"isolation.apk", "media.apk"})
        self.assertEqual(len(PINS), 6)
        verified = (DOMAIN["VISUAL_ROOT"] / "verified.lock").read_text().splitlines()
        self.assertEqual(len(verified), len(PINS))
        for digest, name in PINS.items():
            with self.subTest(name=name):
                step = Path(name).stem
                rows = {r["apk_sha256"] for r in entries if r["step"].split("-")[0] == step}
                self.assertEqual(rows, {digest} if name in reference else set())
                self.assertEqual(DOMAIN["installed_package"]([LAB, digest]), "dev.aether.probes." + step)
                # Independently re-run the SDK signer and unsigned ZIP oracle
                # at fixture validation time. A different valid signer, stale
                # class or duplicated row must not pass on digest length alone.
                signer = DOMAIN["verify_activity"](LAB, digest)
                self.assertEqual(len(signer), 64)
                package = DOMAIN["installed_package"]([LAB, digest])
                component = "dev.aether.visualprobes." + step.capitalize() + "Activity"
                self.assertEqual(verified.count(f"{digest} {name} {signer} {package} 1 {component}"), 1)

    def test_admitted_rows_follow_the_fixtures_like_the_core(self):
        # The same order as admission.rs: a third-party row takes the tag after the fixtures.
        scope = DOMAIN["admitted_rows"].__globals__
        app = ("7c5443c22d6d62c67dfe80df33ea9161ff0fa440f92590bcb45d7008b57613ed org.fossify.math.apk "
               "affdb124d3f4720c2f98dbca9eacba0514fba4306e20a2786c861c3c0d6ff292 org.fossify.math 10 "
               "org.fossify.math.activities.SplashActivity.Green 36")
        original = scope["ADMITTED"]
        with tempfile.TemporaryDirectory() as temporary:
            table = Path(temporary) / "admitted-apps.lock"
            try:
                scope["ADMITTED"] = table
                table.write_text(f"# reviewed\n\n{app}\n")
                rows = scope["admitted_rows"]()
                self.assertEqual(list(rows)[:len(PINS)], list(PINS))
                self.assertEqual(list(rows).index(app.split()[0]) + 2, 2 + len(PINS))
                self.assertEqual(rows[app.split()[0]], app.split(" "))
                for bad in (app.replace(" 10 ", " 10 x "), f"{app}\n{app}", app.removesuffix(" 36"),
                            app.replace(" 36", " 036"), app.replace(" 36", " 0"),
                            app.replace("org.fossify.math ", "dev.aether.probes.math "),
                            (DOMAIN["VISUAL_ROOT"] / "verified.lock").read_text().splitlines()[0]):
                    table.write_text(bad + "\n")
                    with self.assertRaises((RuntimeError, ValueError)):
                        scope["admitted_rows"]()
            finally:
                scope["ADMITTED"] = original
        self.assertEqual(list(scope["admitted_rows"]()), list(scope["VISUAL_ROWS"]))

    def test_substitution_and_tampering(self):
        digest, = [key for key, value in PINS.items() if value == "hello.apk"]
        with tempfile.TemporaryDirectory() as temporary:
            path = Path(temporary)
            for payload in ((LAB / "counter.apk").read_bytes(), (LAB / "hello.apk").read_bytes() + b"x"):
                (path / "hello.apk").write_bytes(payload)
                with self.assertRaisesRegex(ValueError, "unexpected signed APK"):
                    DOMAIN["verify_activity"](path, digest)

    def test_preview_geometry_includes_row_padding(self):
        geometry = DOMAIN["snapshot_geometry"]
        for width, height, stride in ((1080, 2400, 1080), (1200, 2667, 1200),
                                      (1271, 2824, 1272), (3600, 8000, 3600)):
            segment = (stride * height * 4 + 16383) & ~16383
            self.assertEqual(geometry(segment), (width, height, stride))
            for invalid in (segment - 1, segment + 16384):
                self.assertIsNone(geometry(invalid))
        self.assertIsNone(geometry(0))
        # Independent harness factors, including every padded stride.
        from visual_frames import DISPLAY, FACTORS
        for factor in FACTORS:
            width, height = (int(n / factor + 0.5) for n in DISPLAY)
            stride = 4 * ((width + 3) // 4)
            segment = ((stride * height * 4 + 16383) // 16384) * 16384
            self.assertEqual(geometry(segment), (width, height, stride))

    def test_visual_profile_is_complete_and_matches_the_reviewed_product(self):
        self.assertEqual(DOMAIN["visual_display"](), (1080, 2400, 420))
        parse = DOMAIN["parse_visual_display"]
        self.assertEqual(parse(b"1600 900 240"), (1600, 900, 240))
        for invalid in (b"", b"720 1280", b"0 1280 320", b"720 +1280 320",
                        b"720 1280 1281", b"720 1280 320 1", b"16385 900 160"):
            with self.assertRaises(ValueError):
                parse(invalid)
        geometry = DOMAIN["snapshot_geometry"]
        segment = (720 * 2400 * 4 + 16383) & ~16383
        self.assertEqual(geometry(segment, width=720), (720, 2400, 720))

    def test_preview_uses_the_supplied_display(self):
        geometry = DOMAIN["snapshot_geometry"]
        segment = 720 * 1280 * 4
        self.assertIsNone(geometry(segment))
        self.assertEqual(geometry(segment, width=720, height=1280), (720, 1280, 720))
        self.assertEqual(geometry(segment * 4, 720, 1280), (1440, 2560, 1440))
        # Multiple scales of a tiny display occupy the same 16 KiB segment.
        self.assertIsNone(geometry(16384, 20, 30))
        self.assertIsNone(geometry(0, 0, 1280))

    def test_preview_requires_producer_and_private_memory(self):
        for producer in (123, 124):
            with self.subTest(producer=producer), tempfile.TemporaryDirectory() as temporary:
                root = Path(temporary)
                source = root / "ordinary"
                with source.open("wb") as output:
                    output.truncate(((1200 * 2667 * 4 + 16383) // 16384) * 16384)
                sender, receiver = socket.socketpair()
                with sender, receiver, source.open("rb") as file:
                    socket.send_fds(sender, [b"\x01"], [file.fileno()])
                    sender.sendall(struct.pack("<I", producer))
                    with self.assertRaisesRegex(RuntimeError, "invalid visual frame grant"):
                        DOMAIN["preview_visual"](receiver, SimpleNamespace(pid=123), root, None, None, None, None, "Hello")
                self.assertFalse((root / "preview.stdout").exists())

    def test_preview_lifetime(self):
        for case in ("close", "storage", "layer", "owner", "timeout"):
            with self.subTest(case=case), ExitStack() as stack:
                storage, writer = [stack.enter_context(end) for end in socket.socketpair()]
                layer, compositor = [stack.enter_context(end) for end in socket.socketpair()]
                logs = Path(stack.enter_context(tempfile.TemporaryDirectory()))
                def child(name, code):
                    return stack.enter_context(DOMAIN["process"](
                        [sys.executable, "-c", code], [], logs, name))
                owner = child("owner", "import time; time.sleep(5)")
                view = child("view", "import sys; assert sys.stdin.buffer.read() == b'frame'"
                             if case == "close" else "import time; time.sleep(5)")
                supervise = DOMAIN["supervise_preview"]
                if case == "close":
                    supervise(view, (owner,), storage, b"frame", timeout=2)
                    self.assertEqual(view.returncode, 0)
                    continue
                if case == "storage":
                    writer.close()
                if case == "layer":
                    compositor.close()
                if case == "owner":
                    owner.terminate()
                with self.assertRaisesRegex((RuntimeError, ProcessLookupError),
                                            "timeout" if case == "timeout" else "revoked|No such process"):
                    supervise(view, (owner,), storage, bytes(1024 * 1024),
                              timeout=0.1 if case == "timeout" else 2, layer=layer)
            self.assertIsNotNone(view.poll())

    def test_interactive_backpressure(self):
        for case in ("timeout", "unbounded", "resume", "storage", "owner", "foreign", "partial", "view"):
            with self.subTest(case=case), ExitStack() as stack:
                storage, revoke = [stack.enter_context(end) for end in socket.socketpair()]
                channel, source = [stack.enter_context(end) for end in socket.socketpair()]
                gate, release = [stack.enter_context(end) for end in socket.socketpair()]
                logs = Path(stack.enter_context(tempfile.TemporaryDirectory()))

                def child(name, args, descriptors=()):
                    return stack.enter_context(DOMAIN["process"](args, descriptors, logs, name))

                owner = child("app", ["/bin/sleep", "5"])
                broker = child("broker", ["/bin/sleep", "5"])
                view = child("preview", ["/bin/sleep", "5"])
                server = child("server", [sys.executable, "-c",
                    f"import os,sys; os.read({gate.fileno()},1); "
                    "sys.stdout.buffer.write(sys.stdin.buffer.read())"], [gate.fileno()])
                sink = server.stdin.fileno()
                os.set_blocking(sink, False)
                filled = 0
                try:
                    while True:
                        filled += os.write(sink, bytes(4096))
                except BlockingIOError:
                    pass
                os.set_blocking(sink, True)
                packet = struct.pack(">BIII", 9, broker.pid if case == "foreign" else owner.pid, 0, 0)
                source.sendall(packet[:6] if case == "partial" else packet)
                if case == "partial":
                    source.close()
                observers = []

                def observe():
                    observers.append(True)
                    if case == "storage":
                        revoke.close()
                    elif case == "owner":
                        owner.kill()
                    elif case == "view":
                        view.kill()
                    elif case == "resume":
                        timer = Timer(0.1, release.sendall, args=(b"x",))
                        timer.start()
                        stack.callback(timer.join)

                # After resume, force an invalid second close. Only the first
                # close can pass, even when the same write had to be retried.
                if case == "resume":
                    source.sendall(packet)
                error = {"timeout": "timeout", "unbounded": "timeout", "resume": "invalid visual input",
                         "foreign": "invalid visual input", "view": "prematurely"}.get(case, "revoked")
                with self.assertRaisesRegex(RuntimeError, error):
                    DOMAIN["supervise_preview"](view, (owner, broker, server), storage, b"",
                        timeout={"timeout": 0.2, "unbounded": None}.get(case, 2),
                        host_input=channel, before_close=observe)
                self.assertTrue(os.get_blocking(sink))
                self.assertEqual(len(observers), 0 if case in ("partial", "foreign") else 1)
                if case == "resume":
                    server.stdin.close()
                    self.assertEqual(server.wait(timeout=2), 0)
                    self.assertEqual((logs / "server.stdout").read_bytes(), bytes(filled) + packet)
                self.assertIsNone(broker.poll())
            for worker in (owner, broker, server, view):
                self.assertIsNotNone(worker.returncode)

    def test_existing_headless_route(self):
        self.assertEqual(DOMAIN["installed_package"](None), "dev.aether.activityprobe")


if __name__ == "__main__":
    unittest.main()
