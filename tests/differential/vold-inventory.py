"""Negative controls for the directory-only boot inventory. No AVD needed."""
import hashlib
from pathlib import Path
import runpy
import tempfile
import unittest

inventory = runpy.run_path(str(Path(__file__).with_name("binder-domain.py")))["directory_boot"]


class Inventory(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        self.data = self.root / "data"
        (self.data / "misc").mkdir(parents=True)
        self.snapshot = self.root / "session"
        (self.snapshot / "proc").mkdir(parents=True)
        self.areas = self.snapshot / "dev/__properties__"
        self.areas.mkdir(parents=True)
        self.mounts = self.snapshot / "proc/mounts"
        self.manifest = self.snapshot / "manifest.txt"
        self.project(b"system /system ext4 ro 0 0\n")

    def project(self, contents):
        self.mounts.write_bytes(contents)
        self.manifest.write_text(f"file /proc/mounts {hashlib.sha256(contents).hexdigest()} 0 0\n")

    def test_unknown_ota_state_is_not_absence(self):
        self.assertEqual(inventory(self.snapshot, self.data), ["absent", "absent", "0", ""])
        (self.root / "metadata").symlink_to("missing")
        self.assertEqual(inventory(self.snapshot, self.data)[1], "unknown")
        with self.manifest.open("a") as stream:
            stream.write("dir /dev/block\n")
        self.assertEqual(inventory(self.snapshot, self.data)[0], "unknown")

    def test_encryption_declaration_or_indirection_is_refused(self):
        area = self.areas / "default"
        area.write_bytes(b"ro.crypto.type\0file\0")
        with self.assertRaisesRegex(RuntimeError, "encryption property"):
            inventory(self.snapshot, self.data)
        area.unlink()
        area.symlink_to(self.mounts)
        with self.assertRaisesRegex(RuntimeError, "property area"):
            inventory(self.snapshot, self.data)

    def test_unverified_keys_or_mounts_are_refused(self):
        (self.data / "misc/vold").symlink_to("missing")
        with self.assertRaises(RuntimeError):
            inventory(self.snapshot, self.data)
        (self.data / "misc/vold").unlink()
        self.mounts.write_bytes(b"other /system ext4 ro 0 0\n")
        with self.assertRaises(RuntimeError):
            inventory(self.snapshot, self.data)
        self.project(b"/dev/block/guest /data ext4 rw 0 0\n")
        with self.assertRaises(RuntimeError):
            inventory(self.snapshot, self.data)


if __name__ == "__main__":
    unittest.main()
