"""Offline checks on the public run profile. No Android process is needed."""
import contextlib
import io
from pathlib import Path
import runpy
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
HOST = ROOT / "src/core/app/activity"
LOG = runpy.run_path(str(HOST / "hosted.py"))


class Launch(unittest.TestCase):
    def test_profile(self):
        normal = runpy.run_path(str(HOST / "session.py"), init_globals={"HOSTED": ("worker", "window")})
        lab = runpy.run_path(str(ROOT / "tests/differential/binder-domain.py"))
        self.assertFalse(normal["LAB"])
        self.assertTrue(lab["LAB"])
        for key in ("HEALTH", "INSTALLD", "AUDIO", "NETD", "VOLD", "GATEKEEPER"):
            roles = normal[key + "_ROLES"]
            self.assertEqual(normal["owners"](roles), roles[:1])
            self.assertEqual(lab["owners"](roles), roles)
        for action in ("scheduler", "surface_compositor", "reference_properties", "parcels"):
            self.assertNotIn(action, normal)
            self.assertIn(action, lab)

    def test_categories(self):
        pick = LOG["category"]
        prefix = "12-16 09:00:00.012  1392   14 "
        for level, expected in [("E", "err"), ("F", "err"), ("W", "warn"), ("I", None)]:
            self.assertEqual(pick(prefix + level + " Runtime: error warning"), expected)
        self.assertEqual(pick("policy av: caller target"), "policy")
        self.assertIsNone(pick("no failures"))

    def test_retention(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "worker.stderr").write_text("error: bad\nwarning: notice\npolicy av: check\n")
            dest = root / "selected"
            with contextlib.redirect_stderr(io.StringIO()):
                LOG["publish"](root, dest, {"err"}, None)
            self.assertEqual((dest / "filtered.log").read_text(), "[err] worker error: bad\n")
            self.assertEqual(dest.stat().st_mode & 0o777, 0o700)


if __name__ == "__main__":
    unittest.main()
