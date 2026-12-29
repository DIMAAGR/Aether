"""Synthetic captures exercise the comparator itself, never a device."""
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from uuid import UUID

from .selecao import ROOT


class GrantCaptures(unittest.TestCase):
    def test_evidence(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for side in ("android", "aether"):
                for mask in (1, 2, 3):
                    for index, phase in enumerate(("seed", "verify"), 1):
                        target = root / side / str(mask) / phase
                        target.mkdir(parents=True)
                        answer = "" if phase == "seed" else (" denied" if mask != 3 else " allowed")
                        (target / "status").write_text("0")
                        (target / "instance.id").write_text(str(UUID(int=10 * mask + index)))
                        (target / "apk.sha256").write_text("a" * 64)
                        (target / "probe.log").write_text(f"AETHER_DGR3={phase} {mask}{answer}\n")
                        (target / "stderr.log").write_bytes(b"")

            def expect(status):
                result = subprocess.run(
                    [sys.executable, "-B", ROOT / "tests/differential/document_grants.py", root],
                    text=True, capture_output=True, timeout=10,
                )
                self.assertEqual(result.returncode, status, result.stderr)
                self.assertNotIn("Traceback", result.stderr)
                if status == 0:
                    self.assertEqual(result.stdout.count("matching observations"), 3)
                else:
                    self.assertIn("FAILED", result.stderr)

            expect(0)
            check = root / "aether/1/verify"
            for name, bad in [
                ("status", "1"),
                ("instance.id", (check.parent / "seed/instance.id").read_text()),
                ("probe.log", "AETHER_DGR3=verify 1 allowed"),
                ("probe.log", "AETHER_DGR3=verify 1 denied\n" * 2),
                ("probe.log", "AETHER_DGR3=verify 1 denied\nFATAL EXCEPTION: main"),
                ("stderr.log", "JNI DETECTED ERROR"),
                ("apk.sha256", "b" * 64),
                ("stderr.log", None),
            ]:
                with self.subTest(name=name, bad=bad):
                    path = check / name
                    original = path.read_bytes()
                    if bad is None:
                        path.unlink()
                    else:
                        path.write_text(bad)
                    expect(1)
                    path.write_bytes(original)
            # A substituted phase directory must not supply evidence from
            # elsewhere even if the leaf files individually look regular.
            outside = root / "substitute"
            check.rename(outside)
            check.symlink_to(outside, target_is_directory=True)
            expect(1)
