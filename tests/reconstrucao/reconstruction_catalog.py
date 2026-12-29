"""Synthetic catalogs only. No import or execution of the modules under scrutiny."""
from hashlib import sha256
from pathlib import Path
import tempfile
import unittest

from tools.architecture import reconstruction_catalog as catalog


HEADER = "id\ttarget\tname\tfeatures\n"
DIAGNOSTICS = "id\tname\tsha256\tnote\treason\n"
METHOD = "    def test_check(self):\n        return 1\n"
SOURCE = "import unittest\nraise RuntimeError('must not import')\nclass Case(unittest.TestCase):\n"
NAME = "tests.reconstrucao.synthetic.Case.test_check"
ENTRY = f"P1\tpython\t{NAME}\t-\n"
TOOL = "tools.architecture.test_synthetic.Case.test_check"
REASON = "Only records the pre-existing behavior"


class Preflight(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.tests = self.root / "tests/reconstrucao"
        self.tools = self.root / "tools/architecture"
        self.tests.mkdir(parents=True)
        self.tools.mkdir(parents=True)
        self.file = self.tests / "synthetic.py"
        self.file.write_text(SOURCE + METHOD)
        self.manifest = self.tests / "cases.tsv"
        self.manifest.write_text(HEADER + ENTRY)
        self.ledger = self.tools / "diagnostic_methods.tsv"
        self.ledger.write_text(DIAGNOSTICS)

    def check(self):
        return catalog.inspect(self.root)

    def test_methods(self):
        rust = "K2\tlib\tmod::reconstrucao_flow::test_check\tkeystore\n"
        self.manifest.write_text(HEADER + ENTRY + rust)
        report = self.check()
        self.assertEqual(set(report["python"]), {"P1"})
        self.assertEqual(report["python"]["P1"]["name"], NAME)
        self.assertEqual(report["rust"], 1)
        self.assertEqual(report["diagnostics"], {})
        self.file.write_text(SOURCE + "    @unittest.skipUnless(False, 'other OS')\n" + METHOD)
        self.assertTrue(self.check()["python"]["P1"]["decorated"])
        for contents in (METHOD + METHOD, METHOD.replace("test_check", "test_other"),
                         METHOD.replace("self", "self, arg"), METHOD + "    test_check = None\n",
                         METHOD + "\nclass Case(unittest.TestCase): pass\n",
                         METHOD + "\nCase = object\n",
                         METHOD + METHOD.replace("check", "additional")):
            self.file.write_text(SOURCE + contents)
            with self.subTest(contents=contents), self.assertRaises(ValueError):
                self.check()
        self.file.write_text(SOURCE + METHOD)
        for several in (ENTRY, ENTRY.replace("P1", "P2"), rust.replace("K2", "P1")):
            self.manifest.write_text(HEADER + ENTRY + several)
            with self.assertRaises(ValueError):
                self.check()

    def test_diagnostics(self):
        method = METHOD.replace("test_check", "test_observe")
        self.file.write_text(SOURCE + METHOD + method)
        name = NAME.replace("check", "observe")
        digest = sha256(method.encode()).hexdigest()
        note = self.root / "docs/research/reconstrucao/tdd_fixture.md"
        note.parent.mkdir(parents=True)
        note.write_text("D1 test_observe")
        row = f"D1\t{name}\t{digest}\t{note.relative_to(self.root)}\t{REASON}\n"
        self.ledger.write_text(DIAGNOSTICS + row)
        report = self.check()
        self.assertEqual(set(report["python"]), {"P1"})
        self.assertEqual(set(report["diagnostics"]), {"D1"})
        self.assertEqual(report["diagnostics"]["D1"]["reason"], REASON)
        self.assertEqual(report["diagnostics"]["D1"]["name"], name)
        for wrong in (row + row, row + row.replace("D1", "D2"), row.replace("D1", "P1"),
                      row.replace(REASON, " "), row.replace(name, NAME),
                      row.replace(digest, "0"*64), row.replace("test_observe", "test_removed"),
                      row.replace("tdd_fixture.md", "../reconstrucao/tdd_fixture.md")):
            self.ledger.write_text(DIAGNOSTICS + wrong)
            with self.subTest(wrong=wrong), self.assertRaises(ValueError):
                self.check()
        self.ledger.write_text(DIAGNOSTICS + row)
        self.file.write_text(SOURCE + METHOD + method.replace("1", "2"))
        with self.assertRaises(ValueError):
            self.check()
        self.file.write_text(SOURCE + METHOD + method)
        note.write_text("D2 test_observe")
        with self.assertRaises(ValueError):
            self.check()

    def test_origins(self):
        tool = self.tools / "test_synthetic.py"
        tool.write_text(SOURCE + METHOD)
        self.manifest.write_text(HEADER + ENTRY + f"P2\tpython\t{TOOL}\t-\n")
        self.assertEqual(set(self.check()["python"]), {"P1", "P2"})
        dotted = self.tests / "other.child.py"
        self.file.rename(dotted)
        self.manifest.write_text(HEADER + ENTRY.replace("synthetic", "other.child") + f"P2\tpython\t{TOOL}\t-\n")
        with self.assertRaises(ValueError):
            self.check()
        dotted.rename(self.file)
        for mod in ("tests.differential", "other", "tools.profile"):
            self.manifest.write_text(HEADER + ENTRY.replace("tests.reconstrucao", mod))
            with self.assertRaises(ValueError):
                self.check()
        self.manifest.write_text(HEADER + ENTRY + f"P2\tpython\t{TOOL}\t-\n")
        self.file.rename(self.root / "outside")
        self.file.symlink_to(self.root / "outside")
        with self.assertRaises(ValueError):
            self.check()
        self.file.unlink()
        (self.root / "outside").rename(self.file)
        self.tools.rename(self.root / "outside")
        self.tools.symlink_to(self.root / "outside", target_is_directory=True)
        with self.assertRaises(ValueError):
            self.check()
