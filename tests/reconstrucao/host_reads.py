"""Read-count and rejection controls for the campaign's ownership helper."""
from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

from . import host_owners


class HostReads(unittest.TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.base = Path(tmp.name) / "sample"
        self.base.mkdir()
        self.table = {"mod": "front", "child": "part"}
        self.front = self.base / "mod.rs"
        self.child = self.base / "child.rs"
        self.child.write_text("fn part() {}")
        self.frozen = []
        self.text = "fn front() {}\nmod child;\n"
        for marker in ("alpha", "beta"):
            data = f"#[cfg(test)]\nmod {marker} {{ /* é */ }}".encode()
            self.frozen.append((marker, len(data), sha256(data).hexdigest()))
            self.text += data.decode() + "\n"
        self.front.write_text(self.text)
        self.check = host_owners.HostOwners().owners

    def test_counts(self):
        for count in (0, 1, 2):
            with self.subTest(count=count), patch.object(host_owners, "read", wraps=host_owners.read) as observed:
                self.check(self.base, self.table, self.frozen[:count])
                self.assertEqual([call.args[1] if len(call.args) > 1 else "mod"
                                  for call in observed.call_args_list], ["mod", "child"])
        self.front.write_text(self.text.replace("front", "changed"))
        with self.assertRaisesRegex(AssertionError, "front"):
            self.check(self.base, self.table, self.frozen)

    def test_refusals(self):
        old = self.base.with_suffix(".rs")
        old.write_text(self.text.replace("é", "è"))
        with patch.object(host_owners, "read", wraps=host_owners.read) as observed:
            with self.assertRaisesRegex(AssertionError, self.frozen[0][2]):
                self.check(self.base, self.table, self.frozen)
            self.assertEqual(observed.call_count, 1)
            old.write_text(self.text.rstrip()[:-1] + "!")
            observed.reset_mock()
            with self.assertRaisesRegex(AssertionError, self.frozen[1][2]):
                self.check(self.base, self.table, self.frozen)
            self.assertEqual(observed.call_count, 1)
            observed.reset_mock()
            with self.assertRaises(AssertionError):
                self.check(self.base, self.table, [])
            self.assertEqual(observed.call_count, 0)
        old.unlink()
        self.front.write_text(self.text.replace("beta", "gone"))
        with self.assertRaises(ValueError):
            self.check(self.base, self.table, self.frozen)
        for extra in ("mod child;", "fn part() {}"):
            self.front.write_text(self.text + extra)
            with self.assertRaises(AssertionError):
                self.check(self.base, self.table, self.frozen)
