"""Validate parser cache eligibility without starting a system server."""
from pathlib import Path
import hashlib
import os
import runpy
import tempfile
import unittest

mod = runpy.run_path(str(Path(__file__).resolve().parents[2] / "src/core/app/activity/package_cache.py"))


class Projection(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.file = self.root / "Shell-16-1"
        self.file.write_bytes(b"parsed")
        self.file.chmod(0o600)
        self.src = self.root / "profile/Shell.apk"
        self.dst = self.root / "projection/Shell.apk"
        for p in (self.src, self.dst):
            p.parent.mkdir()
            p.write_bytes(b"apk")
        os.utime(self.src, (100,100))
        os.utime(self.src.parent, (100,100))
        self.fd = os.open(self.root, os.O_RDONLY | os.O_DIRECTORY)
        self.addCleanup(os.close, self.fd)

    def preserve(self):
        return mod["eligible"](self.fd, self.file.name, hashlib.sha256(b"parsed").hexdigest(),
                               self.src, self.dst, hashlib.sha256(b"apk").hexdigest())

    def test_private_clone_only(self):
        cache_time = self.file.stat().st_mtime_ns
        self.assertTrue(self.preserve())
        self.assertEqual(self.dst.parent.stat().st_mtime_ns, self.src.parent.stat().st_mtime_ns)
        self.assertEqual(self.file.stat().st_mtime_ns, cache_time)

    def test_missing_or_changed_cache(self):
        before = self.dst.parent.stat().st_mtime_ns
        self.file.write_bytes(b"other")
        self.assertFalse(self.preserve())
        self.file.unlink()
        with self.assertRaises(FileNotFoundError):
            self.preserve()
        self.assertEqual(before, self.dst.parent.stat().st_mtime_ns)

    def test_stale_or_multiple_files(self):
        os.utime(self.file,(100,100))
        self.assertFalse(self.preserve())
        os.utime(self.file,(101,101))
        (self.dst.parent / "split.apk").touch()
        self.assertFalse(self.preserve())

    def test_links_and_mode(self):
        self.file.chmod(0o644)
        self.assertFalse(self.preserve())
        self.file.chmod(0o600)
        os.link(self.file, self.root / "alias")
        self.assertFalse(self.preserve())
        self.file.unlink()
        self.file.symlink_to("alias")
        with self.assertRaises(OSError):
            self.preserve()

    def test_projection_mutation_and_late_source(self):
        self.dst.write_bytes(b"foreign")
        with self.assertRaises(ValueError):
            self.preserve()
        self.dst.write_bytes(b"apk")
        os.utime(self.src, (101,101))
        os.utime(self.file, (101,101))
        self.assertFalse(self.preserve())
        os.utime(self.file, (102,102))
        self.assertTrue(self.preserve())
        self.assertEqual(self.dst.parent.stat().st_mtime, 101)

    def test_reject_linked_cache_before_reading(self):
        (self.root / "system").symlink_to(self.root)
        with self.assertRaises(OSError):
            mod["preserve"](self.root, self.dst.parent, Path(mod["PROFILE"]), {})

    def test_missing_cache_and_other_profile(self):
        self.assertEqual(mod["preserve"](self.root, self.dst.parent, Path(mod["PROFILE"]), {}), 0)
        self.assertEqual(mod["preserve"](self.root, self.dst.parent, Path("other"), {}), 0)


if __name__ == "__main__":
    unittest.main(verbosity=2)
