import json
from pathlib import Path
import tempfile
import threading
import unittest

from batch import Case, Group, run, rust_results
from io import BytesIO


class Batch(unittest.TestCase):
    def test_failure_blocks_only_dependents(self):
        barrier = threading.Barrier(2, timeout=5)

        def failure(path):
            barrier.wait()
            raise RuntimeError("fixture")

        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder) / "run"
            plan = [[Case("broken", "A", "one", failure),
                     Case("peer", "B", "two", lambda p: barrier.wait())],
                    [Case("blocked", "A", "three", lambda p: self.fail(), ("broken",)),
                     Case("live", "B", "four", lambda p: p.mkdir(), ("peer",))]]
            self.assertEqual(run(plan, root), 1)
            rows = [json.loads(line) for line in (root / "results.jsonl").read_text().splitlines()]
            self.assertEqual({r["name"]: r["status"] for r in rows},
                             dict(broken="RECUSED", peer="APPROVED", blocked="BLOCKED", live="APPROVED"))
            self.assertTrue(all((root / r["log"]).exists() for r in rows))

    def test_nested_groups_and_individual_results(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder) / "run"
            leaf = Case("store", "Binder", "identity", lambda p: p.mkdir())
            self.assertEqual(run([[Group("Android", (Group("Keystore", (leaf,)),))]], root), 0)
            self.assertEqual(json.loads((root / "results.jsonl").read_text())["component"],
                             "Android › Keystore › Binder")
            raw = BytesIO()
            sample = b"test a::tests::x ... ok\ntest b::y ... FAILED\ntest b::z ... ignored, live\n"
            rust_results(BytesIO(sample), raw, root)
            self.assertEqual(raw.getvalue(), sample)
            self.assertEqual([json.loads(line)["status"] for line in (root / "tests.jsonl").read_text().splitlines()],
                             ["APPROVED", "RECUSED", "IGNORED"])

    def test_invalid_plan_never_starts(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder) / "run"
            case = Case("first", "A", "one", lambda p: p.mkdir())
            for plan in ([[case], [case]], [[case, Case("other", "B", "two", None, ("first",))]]):
                with self.assertRaises(ValueError):
                    run(plan, root)
                self.assertFalse(root.exists())


if __name__ == "__main__":
    unittest.main()
