"""Offline controls on the checked-in A6 table. No downloads or Android SDK."""
import contextlib
import io
import json
import unittest

from catalog_a6 import A6, HERE, extend


class Catalog(unittest.TestCase):
    def setUp(self):
        self.table = A6.read_text()
        rows = [line.split("\t") for line in self.table.splitlines()]
        records = json.loads((HERE / "catalog.json").read_text())
        self.uses = {apk: {row[1] for row in rows[1:] if row[rows[0].index(apk)] == "sim"}
                     for apk in (r["a6"] for r in records)}
        self.original = "".join("\t".join(row[:13]) + "\n" for row in rows)

    def test_extension_preserves_history_and_is_idempotent(self):
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(extend(self.original, self.uses), self.table)
            self.assertEqual(extend(self.table, self.uses), self.table)
        self.assertEqual(self.uses["Music.apk"], {"audio"})
        self.assertIn("media_metrics", self.uses["org.fossify.musicplayer.apk"])

    def test_changed_client_or_missing_history_is_rejected(self):
        with self.assertRaisesRegex(ValueError, "static evidence diverged"):
            extend(self.table, {"F-Droid.apk": set()})
        with self.assertRaisesRegex(ValueError, "missing original"):
            extend(self.original.replace("F-Droid.apk", "something.apk"), self.uses)

    def test_incomplete_or_duplicated_records_are_rejected(self):
        lines = self.table.splitlines(keepends=True)
        for changed in [lines[:-1], lines[:-1] + [lines[1]], lines[:-1] + ["x\n"]]:
            with self.assertRaises(ValueError):
                extend("".join(changed), self.uses)


if __name__ == "__main__":
    unittest.main()
