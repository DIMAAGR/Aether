"""Negative controls for the explicit Cargo target and its libtest inventory."""
from pathlib import Path
import tempfile
import tomllib
import unittest

from tools.architecture import focused


ROOT = Path(__file__).resolve().parents[2]
HEADER = "id\ttarget\tname\tfeatures\n"
NAME = "reconstrucao_abi::round_trip"
ROW = f"R243-PUB\ttest:reconstrucao\t{NAME}\t-\n"


class TargetCatalog(unittest.TestCase):
    def test_manual(self):
        with (ROOT / "Cargo.toml").open("rb") as manifest:
            targets = tomllib.load(manifest)["test"]
        candidates = [target for target in targets if target["name"] == "reconstrucao"
                      or target["path"] == "tests/reconstrucao/main.rs"]
        self.assertEqual(len(candidates), 1, "the reconstruction target must be explicitly manual")
        target, = candidates
        self.assertEqual(target["name"], "reconstrucao")
        self.assertEqual(target["path"], "tests/reconstrucao/main.rs")
        self.assertTrue(target.get("harness", True))
        self.assertIs(target.get("test"), False)
        self.assertIs(target.get("bench"), False)
        self.assertTrue((ROOT / target["path"]).is_file())

    def compare(self, rows, listing, ignored=""):
        with tempfile.TemporaryDirectory() as folder:
            manifest = Path(folder) / "cases.tsv"
            manifest.write_text(HEADER + rows)
            return focused.integration_catalog(manifest, listing, ignored)

    def test_inventory(self):
        other = "R245-X\tpython\ttests.reconstrucao.item.test_control\t-\n"
        rows = ROW + other + "R245-Y\ttest:reconstrucao\treconstrucao_cli::quiet\t-\n"
        listing = f"reconstrucao_cli::quiet: test\n{NAME}: test\n"
        self.assertEqual(self.compare(rows, listing), 2)
        for table in ("", other, rows + ROW, rows.replace("R245-Y", "R245-X"),
                      rows.replace("quiet\t-", "quiet\tkeystore")):
            with self.subTest(table=table), self.assertRaises(ValueError):
                self.compare(table, listing)

    def test_drift(self):
        good = NAME + ": test\n"
        self.assertEqual(self.compare(ROW, good), 1)
        for bad in ("", good.rstrip(), good * 2, good + "legacy::ignored: test\n",
                    good.replace(": test", ": benchmark"), good.replace(NAME, "other"),
                    "running 1 test\n" + good, good + "\n"):
            with self.subTest(listing=bad), self.assertRaises(ValueError):
                self.compare(ROW, bad)
        with self.assertRaises(ValueError):
            self.compare(ROW, good, good)
