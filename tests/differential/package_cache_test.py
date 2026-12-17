"""Validate parser cache eligibility without starting a system server."""
from pathlib import Path
import hashlib
import os
import runpy
import tempfile
import unittest

mod = runpy.run_path(str(Path(__file__).resolve().parents[2] / "tests/differential/host/package_cache.py"))


class Projection(unittest.TestCase):
    def test_pinned_inventory(self):
        rows = mod["PINS"].read_text().splitlines()
        self.assertEqual(len(rows), 4)
        for row in rows:
            self.assertEqual(len(row.split()), 4)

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

    def test_framework_requires_known_product_and_exact_cache(self):
        profile = self.root / "5f2e4511fb96a7293c3745e8af633388fa78a381e6a4b6eeb6f049e9bed6be17"
        apk = profile / "system/framework/framework-res.apk"
        apk.parent.mkdir(parents=True)
        apk.write_bytes(b"fixture")
        os.utime(apk, (10,10))
        directory = self.root
        for name in ("system", "package_cache", mod["VERSION"]):
            directory = directory / name
            directory.mkdir(mode=0o700)
        cached = directory / mod["FRAMEWORK_CACHE"][0]
        cached.write_bytes(b"parsed")
        cached.chmod(0o600)
        self.assertFalse(mod["framework_cached"](self.root,profile))
        isolated = runpy.run_path(mod["framework_cached"].__globals__["__file__"])
        verify = isolated["framework_cached"]
        verify.__globals__["FRAMEWORK_CACHE"] = (cached.name,hashlib.sha256(b"parsed").hexdigest())
        self.assertTrue(verify(self.root,profile))
        self.assertFalse(verify(self.root,self.root))
        os.utime(apk, (cached.stat().st_mtime+1,)*2)
        self.assertFalse(verify(self.root,profile))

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

    def test_android_verity_oracle(self):
        fixture = Path(__file__).parents[1] / "fixtures/system-server/verity-digests.android15"
        for row in fixture.read_text().splitlines():
            size, expected = row.split()
            data = bytes((i*31 + 7) % 251 for i in range(int(size)))
            self.assertEqual(mod["settings_measurement"](data), expected)

    def test_platform_certificate_prediction_uses_previous_sealed_record(self):
        def string(value):
            return len(value).to_bytes(2, "big") + value

        def intern(value):
            return b"\xff\xff" + string(value)

        apk = self.root / "system/framework/framework-res.apk"
        apk.parent.mkdir(parents=True)
        apk.write_bytes(b"fixture")
        objects = self.root / "objects"
        objects.mkdir()
        data = (b"ABX\0\x10\x32" + intern(b"packages") + b"\x32" + intern(b"package")
                + b"\x2f" + intern(b"name") + string(b"android")
                + b"\x2f" + intern(b"codePath") + string(b"/system/framework/framework-res.apk")
                + b"\x9f" + intern(b"ft") + (100000).to_bytes(8, "big")
                + b"\x33\0\1\x33\0\0\x11")
        digest = mod["settings_measurement"](data)
        record = objects / ("b-" + digest)
        record.write_bytes(data)
        reference = (digest, record.stat().st_ino, 0o660)
        check = mod["framework_unchanged"]
        os.utime(apk, (100, 100))
        self.assertTrue(check(self.root, reference, self.root))
        os.utime(apk, (101, 101))
        self.assertFalse(check(self.root, reference, self.root))
        record.write_bytes(data[:-1])
        with self.assertRaises(ValueError):
            check(self.root, reference, self.root)

    def test_missing_cache_and_other_profile(self):
        self.assertEqual(mod["preserve"](self.root, self.dst.parent, Path(mod["PROFILE"]), {}), 0)
        self.assertEqual(mod["preserve"](self.root, self.dst.parent, Path("other"), {}), 0)


if __name__ == "__main__":
    unittest.main(verbosity=2)
