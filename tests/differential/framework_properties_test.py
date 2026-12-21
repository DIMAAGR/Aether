"""Own fixture snapshot controls for the pinned read-only property areas."""
import hashlib
from pathlib import Path
import runpy
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
PROFILE = runpy.run_path(str(HERE / "framework-probe.py"))
ARTIFACTS = PROFILE["ARTIFACTS"]
PROJECT = PROFILE["project_framework_properties"]
GUEST = "/dev/__properties__/properties_serial"
DIGEST = hashlib.sha256(b"reference").hexdigest()
OTHER = hashlib.sha256(b"current").hexdigest()


class FrameworkPropertiesTest(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name).resolve()
        self.source = self.root / "source"
        self.destination = self.root / "projection"
        self.store = ARTIFACTS["Store"](self.root / "store")
        self.serial = self.source / GUEST.lstrip("/")
        self.serial.parent.mkdir(parents=True)
        self.serial.write_bytes(b"current")
        self.manifest = self.source / "manifest.txt"
        self.manifest.write_text(f"file {GUEST} {OTHER} 0 0\n")
        fixture = self.root / "reference"
        fixture.write_bytes(b"reference")
        self.store.put(fixture, DIGEST)

    def test_private_projection_keeps_source(self):
        changes = PROJECT(self.source, self.destination, {GUEST: DIGEST}, self.store)
        self.assertEqual(changes, {GUEST: {"before": OTHER, "reference": DIGEST}})
        self.assertEqual((self.destination / GUEST.lstrip("/")).read_bytes(), b"reference")
        self.assertEqual((self.destination / "manifest.txt").read_text(), f"file {GUEST} {DIGEST} 0 0\n")
        self.assertEqual(self.serial.read_bytes(), b"current")
        self.assertEqual(self.manifest.read_text(), f"file {GUEST} {OTHER} 0 0\n")
        self.assertEqual(PROJECT(self.destination, self.root / "unused", {GUEST: DIGEST}, self.store), {})

    def test_inconsistent_manifest_is_rejected_before_clone(self):
        self.manifest.write_text(f"file {GUEST} {DIGEST} 0 0\n")
        with self.assertRaises(RuntimeError):
            PROJECT(self.source, self.destination, {GUEST: DIGEST}, self.store)
        self.assertFalse(self.destination.exists())
        self.assertEqual(self.serial.read_bytes(), b"current")


if __name__ == "__main__":
    unittest.main()
