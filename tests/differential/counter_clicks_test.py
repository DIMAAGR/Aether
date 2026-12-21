"""Offline protocol controls. Synthetic records never count as an APK run."""
import hashlib
import json
from pathlib import Path
import tempfile
import unittest

from counter_clicks import audit, calibration, guest_clock, mutations, dispatches, COMPONENT, FLOW, PACKAGE


class Receipts(unittest.TestCase):
    def test_text_draw_order(self):
        text = ("mutation id=1 pid=9 before_ns=1 after_ns=2 draw_ns=3\n"
                "mutation id=2 pid=9 before_ns=4 after_ns=5 draw_ns=6")
        self.assertEqual(len(mutations(text, 9)), 2)
        for bad in ("", text * 2, text.replace("pid=9", "pid=8"),
                    text.replace("before_ns=4", "before_ns=2"), text.replace("id=2", "id=1")):
            with self.assertRaises(ValueError):
                mutations(bad, 9)

    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.log = Path(work.name)
        (self.log / "clicks").mkdir()
        self.build()

    def build(self, target=2, clock=None):
        self.write("installer.stdout", [f"PackageManager resolved {COMPONENT} uid=10009",
                                        f"ActivityManager accepted {COMPONENT}"])
        self.write("activity-probe.stdout", [f"visual: {step} {PACKAGE}" for step in (
            "observing", "paused", "stopped", "destroyed finishing")])
        self.write("managed.stdout", [f"visual: input finished pid=9 action={a} x=540 y=1259"
                                      for a in (0, 1)*target] + ["visual: finish accepted pid=9"])
        rows = [dict(event=s, pid=9) for s in FLOW]
        rows[3:3] = [dict(event="worker.activity-probe.started", pid=9), dict(event="worker.preview.started", pid=10)]
        rows[-3:-3] = [dict(event="worker.preview.already_exited.reaped", pid=10, returncode=0)]
        rows[-1:-1] = [dict(event="worker.activity-probe.reaped", pid=9)]
        self.write("activation.jsonl", list(map(json.dumps, rows)))
        scene = ["surfaceflinger: acknowledged update=3 listener=1 layer=4 owner=9 config=0 hidden=false region=[0, 0, 1080, 2400]",
                 "surfaceflinger: submitted focus to inputflinger"]
        for i in range(2, target + 3):
            scene.extend([f"surfaceflinger: queued layer=4 number={i} id={9 << 32}",
                          f"surfaceflinger: visible package={PACKAGE} pid=9 layer=4 frame={i}"])
        self.write("authority.stderr", scene)
        lines = ([clock] if clock else []) + [
            "window=55 source=APK RGBX=1200x2667", "window focus acquired", "drawable dropped frame=1"]
        for value in range(target + 1):
            frame = 2 + value
            t = frame * 1000
            if value:
                for action in (0, 1):
                    u = t - 100 + action * 10
                    lines.append(f"pointer id={value} action={action} received_ns={u} mapped_ns={u+2} sent_ns={u+4}")
            data = bytes([value])
            (self.log / f"clicks/count-{value}.png").write_bytes(data)
            digest = hashlib.sha256(data).hexdigest()
            lines.extend([f"frame id={frame} received_ns={t-10} submit_ns={t-5} presented_ns={t} receipt_ns={t+10}",
                          f"presented={frame} time={t/1e9:.9f}",
                          f"counter value={value} frame={frame} begin_ns={t+15} ocr_ns=5 verified_ns={t+30} "
                          f"sha256={digest} text=Count:{value}"])
        self.write("preview.stdout", lines + ["window focus lost", "close sent", "revoked"])

    def write(self, name, lines):
        (self.log / name).write_text("\n".join(lines) + "\n")

    def test_dispatch_intervals(self):
        text = "\n".join(f"dispatch id={1+i//2} action={i%2} pid=9 tid=11 received_ns={10*i} "
                         f"authorized_ns={10*i+1} created_ns={10*i+3} injecting_ns={10*i+4} "
                         f"finished_ns={10*i+9}" for i in range(4))
        self.assertEqual(dispatches(text, 9)[2]["durations_ns"]["inject"], 5)
        for bad in ("", text+ "\n"+text, text.replace("pid=9", "pid=8"),
                    text.replace("created_ns=3 ", "created_ns=0 ")):
            with self.assertRaises(ValueError):
                dispatches(bad, 9)

    def test_correlated(self):
        result = audit(self.log)
        self.assertEqual([c["up_to_present_ns"] for c in result["clicks"]], [90, 90])
        self.assertEqual([c["frame"] for c in result["counts"]], [2, 3, 4])

    def test_relay(self):
        lines = [f"evidência {self.log}"]
        for gesture in (1, 2):
            for action in (0, 1):
                at = 1905 + gesture*1000 + 10*action
                lines.append(f"relay id={gesture} action={action} pid=11 tid=12 "
                             f"begin_ns={at} forwarded_ns={at+3} cpu_ns=1")
        self.write("relay", lines)
        path = self.log / "relay"
        self.assertEqual(audit(self.log, path)["clicks"][1]["up"]["relay"]["tid"], 12)
        for bad in (lines[:-1], lines + lines[-1:], [lines[0], lines[2], lines[1], *lines[3:]],
                    ["evidência foreign", *lines[1:]], [*lines[:-1], lines[-1].replace("tid=12", "tid=2")]):
            self.write("relay", bad)
            with self.assertRaises(ValueError):
                audit(self.log, path)

    def test_statistical_load(self):
        clock = "clock mach_ns=100 monotonic_ns=350 spread_ns=40 target=5 gap_low_ms=0 gap_high_ms=400"
        self.build(5, clock)
        result = audit(self.log)
        self.assertEqual((len(result["clicks"]), result["clock"]["offset_ns"]), (5, 250))
        self.build(5, clock + "\nclock_end mach_ns=1100 monotonic_ns=1360 spread_ns=40")
        to_guest = guest_clock(audit(self.log)["clock"])
        self.assertEqual((to_guest(100), to_guest(600), to_guest(1100)), (350, 855, 1360))
        text = "\n".join(f"mutation id={i} pid=9 before_ns={3*i} after_ns={3*i+1} draw_ns={3*i+2}"
                         for i in range(1, 6))
        self.assertEqual(len(mutations(text, 9, 5)), 5)
        with self.assertRaises(ValueError):
            mutations(text, 9)
        for bad in (clock.replace("target=5", "target=4"), clock.replace("target=5", "target=201"),
                    clock.replace("spread_ns=40", "spread_ns=2000000"), clock + "\n" + clock):
            self.build(5, bad)
            with self.assertRaises(ValueError):
                audit(self.log)

    def test_explicit_delay_schedule(self):
        clock = "clock mach_ns=100 monotonic_ns=350 spread_ns=40 target=3 gap_low_ms=0 gap_high_ms=400"
        self.assertNotIn("delays_ms", calibration(clock))
        row = "counter delays_ms=0,400,12"
        self.assertEqual(calibration(row + "\n" + clock)["delays_ms"], [0, 400, 12])
        for malformed in (row, row + "\n" + row + "\n" + clock,
                          clock + "\ncounter delays_ms=0,400",
                          clock + "\ncounter delays_ms=0,401,12",
                          clock + "\ncounter delays_ms=0,,12",
                          clock + "\ncounter delays_ms=0,-1,12"):
            with self.assertRaises(ValueError):
                calibration(malformed)

    def test_reject_altered_strip(self):
        (self.log / "clicks/count-1.png").write_bytes(b"changed")
        with self.assertRaisesRegex(ValueError, "altered"):
            audit(self.log)

    def test_reject_inconsistent_records(self):
        cases = [
            ("preview.stdout", "counter value=1 frame=3", "counter value=1 frame=1"),
            ("preview.stdout", "Count:1", "Count:2"),
            ("preview.stdout", "received_ns=3900", "received_ns=3010"),
            ("preview.stdout", "action=1", "action=3"),
            ("preview.stdout", "pointer id=1", "window focus lost\npointer id=1"),
            ("preview.stdout", "receipt_ns=3010", "receipt_ns=2999"),
            ("preview.stdout", "presented=3", "dropped=3"),
            ("authority.stderr", "owner=9", "owner=8"),
            ("authority.stderr", "layer=4 frame=2", "layer=3 frame=2"),
            ("authority.stderr", "id=38654705664", "id=0"),
            ("installer.stdout", "uid=10009", "uid=10008"),
            ("managed.stdout", "pid=9 action=1", "pid=10 action=1"),
            ("managed.stdout", "x=540", "x=0"),
            ("activation.jsonl", "readiness.withdrawn", "readiness.missing"),
            ("activation.jsonl", "core.visual.destroyed", "core.visual.finish"),
            ("activity-probe.stdout", "destroyed finishing", "destroyed"),
        ]
        for name, before, after in cases:
            with self.subTest(field=before):
                path = self.log / name
                original = path.read_text()
                self.assertIn(before, original)
                path.write_text(original.replace(before, after, 1))
                try:
                    with self.assertRaises((ValueError, RuntimeError)):
                        audit(self.log)
                finally:
                    path.write_text(original)


if __name__ == "__main__":
    unittest.main()
