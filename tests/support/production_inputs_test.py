import tempfile
from pathlib import Path
import unittest

from production_inputs import allowed, difference, inputs


class ProductionInputs(unittest.TestCase):
    def test_compiler_inputs_and_profiles(self):
        with tempfile.TemporaryDirectory(prefix="aether space ") as directory:
            root = Path(directory).resolve()
            depfile = root / "input.d"
            quote = lambda p: str(p).replace(" ", "\\ ")
            target = quote(root / "target/release/aether")
            base = f"{target}: {quote(root / 'src/main.rs')} src/lib.rs \\\n tests/fixtures/with\\ space.xml src/core/../core/app/../../..//tests/fixtures/another.xml\n"
            depfile.write_text(base + "tests/phony.rs:\n")
            expected = {"tests/fixtures/with space.xml", "tests/fixtures/another.xml"}
            self.assertEqual(inputs(depfile, root, "default"), expected)
            with self.assertRaisesRegex(ValueError, "profile"):
                inputs(depfile, root, "keystore")
            depfile.write_text(base.strip() + " src/hosted.rs\n")
            self.assertEqual(inputs(depfile, root, "keystore"), expected)
            with self.assertRaisesRegex(ValueError, "profile"):
                inputs(depfile, root, "default")
            for invalid in ("", "foreign: src/main.rs src/lib.rs\n", target + ": src/main.rs\n"):
                depfile.write_text(invalid)
                with self.assertRaises(ValueError):
                    inputs(depfile, root, "default")

    def test_reviewed_exceptions_must_match_exactly(self):
        with tempfile.TemporaryDirectory() as directory:
            lock = Path(directory) / "inputs.tsv"
            header = "profile\tpath\towner\treason\n"
            row = "default\ttests/known\tcore\tshared fixture\n"
            lock.write_text(header + row + "keystore\ttests/known\tcore\tshared fixture\n")
            expected = allowed(lock, "default")
            self.assertEqual(difference({"tests/known"}, expected), ([], []))
            self.assertEqual(difference({"tests/new"}, expected), (["tests/new"], ["tests/known"]))
            for invalid in (row + row, "default\ttests/../src\tcore\tbad\n", "unknown\ttests/known\tcore\tbad\n"):
                lock.write_text(header + invalid)
                with self.assertRaises(ValueError):
                    allowed(lock, "default")


if __name__ == "__main__":
    unittest.main()
