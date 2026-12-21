"""Offline controls for Calculator screenshot collection."""
import hashlib
from pathlib import Path
import tempfile
import unittest

from calculator_controls import BUTTONS, SCREENS, script, verify_capture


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
