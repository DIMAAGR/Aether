"""Local AIDL numbering controls, independent of Android SDK availability."""
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from aidl_tables import interface


class Codes(unittest.TestCase):
    def parse(self, methods):
        with TemporaryDirectory() as directory:
            path = Path(directory) / "IProbe.aidl"
            path.write_text("package probe; interface IProbe { " + methods + " }")
            return [(code, name, oneway) for _, code, name, oneway in interface(path)[0]]

    def test_first_call_applies_to_explicit_ids_including_gaps(self):
        self.assertEqual(self.parse("void first() = 0; void volume() = 29; void create() = 34;"),
                         [(1, "first", False), (30, "volume", False), (35, "create", False)])

    def test_implicit_ids_and_oneway(self):
        self.assertEqual(self.parse("oneway void send(); boolean read();"),
                         [(1, "send", True), (2, "read", False)])

    def test_ambiguous_ids_are_rejected(self):
        for source in ["void a() = 0; void b();", "void a() = 1; void b() = 1;"]:
            with self.assertRaises(ValueError):
                self.parse(source)


if __name__ == "__main__":
    unittest.main()
