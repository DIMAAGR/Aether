"""A verified position belongs to its full file revision, including for homonyms."""
import hashlib
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

from tools.architecture import review


class Positions(unittest.TestCase):
    def run_review(self, data, rows, points=("3:4", "8:4")):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            command = root / "tools/architecture/review.py"
            command.parent.mkdir(parents=True)
            shutil.copyfile(review.__file__, command)
            (root / "src").mkdir()
            (root / "src/a.rs").write_bytes(data)
            notes = root / "docs/research/reconstrucao"
            (notes / "indices").mkdir(parents=True)
            (notes / "proof.md").write_text("reviewed")
            (notes / "indices/revisoes.tsv").write_text(
                review.HEADER + "\n" + "".join(
                    f"a.rs\t{point}\tcheck\t{digest}\t{decision}\tproof.md\n"
                    for point, digest, decision in rows))
            receipt = root / "inventory"
            receipt.write_text(f"call-file\ta.rs\t{len(data)}\n" + "".join(
                f"call-function\ta.rs\t{point}\tcheck\t0\t0\t0\t0\n" for point in points))
            return subprocess.run([sys.executable, "-B", str(command), str(receipt)],
                                  text=True, capture_output=True, cwd=root)

    def test_pairing(self):
        a, b = [hashlib.sha256(data).hexdigest() for data in [b"a", b"b"]]
        rows = [("3:4,8:4", f"{a},{b}", "changed"), ("8:4,3:4", f"{a},{b}", "kept")]
        for data, want in [(b"a", ["changed", "kept"]), (b"b", ["kept", "changed"])]:
            result = self.run_review(data, rows)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual([r.split("\t")[-2] for r in result.stdout.splitlines()[1:]], want)
        unknown = self.run_review(b"c", rows)
        self.assertEqual(unknown.returncode, 1)
        self.assertEqual(unknown.stdout.count("\trecheck\t"), 2)
        moved = self.run_review(b"b", rows, ("3:4", "9:4"))
        self.assertEqual(moved.returncode, 1)
        self.assertIn("review needs relocation: a.rs:8:4", moved.stderr)
        self.assertIn("\tpending\t", moved.stdout)

    def test_invalid(self):
        a, b = [hashlib.sha256(data).hexdigest() for data in [b"a", b"b"]]
        for data in (b"a", b"b"):
            previous = self.run_review(data, [("3:4", f"{a},{b}", "kept")])
            self.assertEqual(previous.returncode, 0)
            self.assertIn("\tkept\t", previous.stdout)
            for invalid in [
                [("3:4", f"{a},{a}", "kept")],
                [("3:4,8:4", a, "changed")],
                [("3:4,0:4", f"{a},{b}", "kept")],
                [("3:4,8:4", f"{a},{b}", "changed"), ("8:4", f"{a},{b}", "kept")],
            ]:
                with self.subTest(data=data, rows=invalid):
                    result = self.run_review(data, invalid)
                    self.assertNotEqual(result.returncode, 0)
                    self.assertIn("invalid review", result.stderr)
                    self.assertEqual(result.stdout, "")
