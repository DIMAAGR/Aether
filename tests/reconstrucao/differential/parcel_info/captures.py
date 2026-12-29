"""PIF6 exercises the comparison with synthetic evidence only."""
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


class ParcelCaptures(unittest.TestCase):
    def test_captures(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            ok = "I/Probe: AETHER_PIF5=ok 2130771968 2130771969 0 0 1073741824 1073741824 3\n"
            for side in ("android", "aether"):
                folder = root / side
                folder.mkdir()
                (folder / "status").write_text("0")
                (folder / "instance.id").write_text("56fbb0dd-fb4d-4b5b-9d5d-fc4032e815d5" if side == "android" else "session-4")
                (folder / "apk.sha256").write_text("1" * 64)
                (folder / "probe.log").write_text(ok)
                (folder / "stderr.log").write_text("")

            def expect(code):
                result = subprocess.run([sys.executable, "-B", Path(__file__).with_name("compare.py"), root],
                                        capture_output=True, text=True, timeout=10)
                self.assertEqual(result.returncode, code, result.stderr)
                self.assertNotIn("Traceback", result.stderr)
                if code:
                    self.assertIn("FAILED", result.stderr)
                else:
                    self.assertIn("matching", result.stdout)

            expect(0)
            for name, change in [
                ("apk.sha256", "2" * 64), ("status", "1"), ("instance.id", ""),
                ("probe.log", ""), ("probe.log", ok + ok),
                ("probe.log", ok.replace("1968", "1969")), ("probe.log", ok.replace(" 0 0 ", " 1 0 ")),
                ("probe.log", ok + "FATAL EXCEPTION: main"), ("stderr.log", "JNI DETECTED ERROR"),
                ("stderr.log", None),
            ]:
                file = root / "aether" / name
                old = file.read_bytes()
                if change is None:
                    file.unlink()
                else:
                    file.write_text(change)
                expect(1)
                file.write_bytes(old)
            for side in ("android", "aether"):
                (root / side / "probe.log").write_text(ok.replace("2130771968", "0"))
            expect(1)
            for side in ("android", "aether"):
                (root / side / "probe.log").write_text(ok)
            folder = root / "android"
            folder.rename(root / "other")
            folder.symlink_to(root / "other", target_is_directory=True)
            expect(1)
