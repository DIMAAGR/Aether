"""Offline checks for the two independent Calculator controls."""
import hashlib
from pathlib import Path
import tempfile
import unittest

from calculator_navigation import script_for, verify


class Navigation(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.session = Path(temp.name)
        self.log = self.session / "preview.stdout"

    def make_log(self, case):
        steps = [line.split() for line in script_for(case).read_text().splitlines()
                 if line and not line.startswith("#")]
        lines = [f"script steps={len(steps)} drawable=1080x2400"]
        frame = 1
        for i, (op, *args) in enumerate(steps, 1):
            prefix = f"script step={i} "
            if op == "tap":
                message = f"tap x={args[0]} y={args[1]} frame={frame}"
                frame += 1
                if args in (["120", "600"], ["660", "210"], ["660", "338"]):
                    frame = 30
            elif op == "resize":
                frame += 1
                lines.append(f"resize presented={args[0]}x{args[1]} frame={frame}")
                message = f"resize={args[0]}x{args[1]} frame={frame}"
            elif op == "wait":
                message = f"wait={args[0]}"
            elif op == "close":
                prefix, message = "script ", f"complete steps={i}"
            else:
                if op == "match" and args[-1].startswith("1ca47570f5b37077"):
                    lines.append("panel receipt=2305843009213693970 alpha=1.0 time=13")
                    frame = 6917529027641081874
                name = op if op in ("match", "expect") else args[0]
                image = (b"resized base" if case == "resize" and name in ("base", "dismissed")
                         else name.encode())
                (self.session / f"{i}-{name}.png").write_bytes(image)
                marker = args[-1][:16] if op == "match" else args[-1]
                message = f"{op}={marker} frame={frame} sha256={hashlib.sha256(image).hexdigest()}"
            lines.append(f"{prefix}{message} at_ms={i}")
        self.log.write_text("\n".join(lines))
        verify(self.session, case)
        return lines

    def reject(self, case, lines):
        self.log.write_text("\n".join(lines))
        with self.assertRaises(ValueError):
            verify(self.session, case)

    def test_modal_must_follow_tap_and_be_visible(self):
        lines = self.make_log("menu")
        receipt = lines.pop(9)
        self.reject("menu", lines)
        for i, entry in [(6, receipt), (9, receipt.replace("1.0", "0.0")),
                         (9, receipt.replace("3970", "3971"))]:
            self.reject("menu", lines[:i] + [entry] + lines[i:])

    def test_unchanged_pixels_keep_their_original_visible_receipt(self):
        lines = self.make_log("menu")
        receipt = next(i for i, line in enumerate(lines) if line.startswith("panel receipt="))
        repeated = lines[receipt].replace("3970", "3971")
        lines.insert(receipt + 1, repeated)
        self.log.write_text("\n".join(lines))
        verify(self.session, "menu")
        lines.insert(receipt + 2, repeated.replace("alpha=1.0", "alpha=0.0"))
        self.reject("menu", lines)

    def test_resize_requires_its_actual_new_presentation(self):
        lines = self.make_log("resize")
        at = next(i for i, line in enumerate(lines) if line.startswith("resize presented="))
        self.reject("resize", lines[:at] + lines[at+1:])
        self.reject("resize", lines[:at] + [lines[at].replace("1640", "1650")] + lines[at+1:])
        self.reject("resize", lines[:at] + [lines[at].replace("frame=2", "frame=1")] + lines[at+1:])
        dismissed, = self.session.glob("*-dismissed.png")
        dismissed.write_bytes(b"different")
        self.reject("resize", lines)

    def test_destination_requires_fresh_base_and_the_preserved_expression(self):
        for case in ("settings", "about"):
            lines = self.make_log(case)
            heading = next(i for i, line in enumerate(lines) if f" snapshot={case} " in line) - 1
            returned = next(i for i, line in enumerate(lines) if " snapshot=returned " in line)
            for bad in (
                lines[:heading] + [lines[heading].replace("frame=30", "frame=6917529027641081874")] + lines[heading+1:],
                lines[:heading] + [lines[heading].replace("expect=", "foreign=").replace("match=", "foreign=")] + lines[heading+1:],
                lines[:returned-1] + lines[returned:],
                lines[:-2],
            ):
                self.reject(case, bad)
            (self.session / "19-returned.png").write_bytes(b"wrong image")
            self.reject(case, lines)

    def test_return_needs_fresh_content_and_evaluation(self):
        lines = self.make_log("visit")
        self.reject("visit", lines[:-4] + lines[-1:])
        self.reject("visit", lines[:14] + [lines[14].replace("frame=6", "frame=5")] + lines[15:])
        self.reject("visit", lines[:16] + [lines[17], lines[16]] + lines[18:])
        self.reject("visit", lines[:-1])
        (self.session / "15-returned.png").write_bytes(b"wrong")
        self.reject("visit", lines)
