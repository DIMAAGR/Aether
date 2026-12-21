"""Offline controls for Calculator screenshot collection."""
import hashlib
from pathlib import Path
import tempfile
import unittest

from calculator_controls import BUTTONS, NATIVE, SCREENS, WEB, script, verify_capture


class Controls(unittest.TestCase):
    def test_all_taps_guarded_by_parent_pixels(self):
        for name, (case, x, y) in BUTTONS.items():
            with self.subTest(name=name):
                title, digest = SCREENS[case]
                self.assertEqual(script(name).splitlines()[-6:], [
                    f"match 0 0 1080 2400 {digest}", f"snapshot {title}",
                    f"tap {x} {y}", "wait 2000", "snapshot after", "close",
                ])

    def test_tap_receipt_and_revoke_are_required(self):
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp)
            image = b"receipt"
            (p / "14-after.png").write_bytes(image)
            digest = hashlib.sha256(image).hexdigest()
            good = ("script step=12 tap x=208 y=336 frame=15 at_ms=4000\n"
                    f"script step=14 snapshot=after frame=16 sha256={digest} at_ms=6100\n"
                    "script complete steps=15 at_ms=6101\nrevoked\n")
            log = p / "preview.stdout"
            log.write_text(good)
            verify_capture("length", p)
            for invalid in [good.replace("x=208", "x=210"), good.replace("frame=16", "frame=15"),
                            good.replace(digest, "0" * 64), good.removesuffix("revoked\n")]:
                log.write_text(invalid)
                with self.assertRaises(ValueError):
                    verify_capture("length", p)

    def test_two_returns_require_distinct_child_parent_expression_and_result(self):
        from calculator_controls import DESTINATIONS, verify_back

        self.assertEqual(set(DESTINATIONS), set(BUTTONS) - {"widget"} - NATIVE)
        self.assertEqual(len(set(DESTINATIONS.values())), len(DESTINATIONS))
        for name, title in {**DESTINATIONS, **dict.fromkeys(NATIVE)}.items():
            with self.subTest(name=name), tempfile.TemporaryDirectory() as tmp:
                p = Path(tmp)
                steps = [line for line in script(name, True).splitlines() if line and not line.startswith("#")]
                self.assertEqual(steps.count("tap 74 80"), 1 if title is None else 2)
                self.assertEqual(steps.count("tap 944 2250"), 1)
                if title:
                    self.assertIn(f"match 0 0 1080 150 {title}", steps)
                _, x, y = BUTTONS[name]
                output = []
                frame = 0
                for step, line in enumerate(steps, 1):
                    op, *args = line.split()
                    if title is None and line in (f"tap {x} {y}", "tap 200 935", "tap 74 80"):
                        output.append(f"script step={step} tap x={args[0]} y={args[1]} frame={frame} at_ms=1")
                        if name in WEB and line == f"tap {x} {y}":
                            output.append("web handoff resolved, automation denied")
                        elif line == "tap 200 935":
                            output.extend(["locale picker shown choices=3", "locale picker cancelled"])
                        continue
                    if op == "match":
                        frame = (1 << 62) + 1 if steps[step] == "snapshot menu" else step
                        marker, key = f"match={args[-1][:16]}", "match"
                    elif op == "snapshot":
                        marker, key = f"snapshot={args[0]}", args[0]
                    else:
                        continue
                    data = key.encode()
                    (p / f"{step}-{key}.png").write_bytes(data)
                    output.append(f"script step={step} {marker} frame={frame} sha256={hashlib.sha256(data).hexdigest()} at_ms=1")
                output.extend([f"script complete steps={len(steps)} at_ms=2", "revoked", ""])
                log = p / "preview.stdout"
                good = "\n".join(output)
                log.write_text(good)
                verify_back(name, p)
                required = (["web handoff resolved, automation denied", f"tap x={x}", "tap x=74"]
                            if name in WEB else ["locale picker shown", "locale picker cancelled"] if name == "language" else ["snapshot=after", "snapshot=parent"])
                for marker in required + ["snapshot=returned", "snapshot=result", "revoked"]:
                    log.write_text(good.replace(marker, "missing"))
                    with self.assertRaises(ValueError):
                        verify_back(name, p)
