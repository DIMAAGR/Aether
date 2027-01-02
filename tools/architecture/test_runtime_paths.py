"""Only the complete QuickCore input relocation can reproduce the old bytes."""
import unittest

from tools.architecture import inventory


class RuntimePaths(unittest.TestCase):
    def test_exact_relocation(self):
        name = "tests/fixtures/system-server/local_codecs.py"
        old = b"target/m05-media/lib target/m05-window-manager/layer-profile/lib"
        new = b"essentials/android/media/lib essentials/android/window-manager/layer-profile/lib"
        self.assertEqual(inventory.reference_digest(name, new), inventory.digest(old))
        for bad in [new + b" ", new.replace(b"/lib", b"/other")]:
            self.assertNotEqual(inventory.reference_digest(name, bad), inventory.digest(old))
        with self.assertRaises(ValueError):
            inventory.reference_digest(name, new.replace(b"essentials/android/media", b"target/m05-media"))
        self.assertEqual(inventory.reference_digest("other.py", new), inventory.digest(new))
