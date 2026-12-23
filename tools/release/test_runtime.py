import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
from zipfile import ZipFile

import runtime


class RuntimeTests(unittest.TestCase):
    def test_rejects_laboratory_files_and_paths_outside_the_bundle(self):
        for name in ("../outside", "host/java/../../etc/passwd", "/tmp/file",
                     "essentials/apps/a.apk", "essentials/art/m03-memory.dex",
                     "essentials/graphics/probe.so", "target/store/git/private.key",
                     "host/java/.DS_Store", "host/java/tests/data"):
            with self.subTest(path=name), self.assertRaises(ValueError):
                runtime.valid(name)

    def test_one_archive_object_and_distinct_installed_inodes(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            src, archive, dest = root / "src", root / "base.zip", root / "out"
            for name in runtime.REQUIRED:
                f = src / name
                f.parent.mkdir(parents=True, exist_ok=True)
                f.write_bytes(b"data")
            (src / "host/java/bin/java").chmod(0o755)
            runtime.freeze(src, archive)
            with ZipFile(archive) as z:
                self.assertEqual(len(z.namelist()), 2)
            pin = root / "pin"
            pin.write_text(runtime.checksum(archive))
            with patch.object(runtime, "PIN", pin):
                runtime.restore(archive, dest, pin)
                a, b = dest / "host/java/bin/java", dest / "host/java/lib/modules"
                self.assertFalse(a.samefile(b))
                self.assertTrue(a.stat().st_mode & 0o111)
                self.assertFalse(b.stat().st_mode & 0o111)
                with archive.open("ab") as f:
                    f.write(b"altered")
                with self.assertRaises(ValueError):
                    runtime.restore(archive, root / "incomplete", pin)
                self.assertFalse((root / "incomplete").exists())
