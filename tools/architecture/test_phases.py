"""Controls for the phase boundary, independent of the developer's worktree."""
import unittest
import tempfile
from pathlib import Path
from tools.architecture import phases


class Phases(unittest.TestCase):
    a = "shared/a.rs#11:2#read"
    b = "shared/b.rs#22:3#view"

    def record(self, **changes):
        data = dict(id=self.a, current=self.a, decision="keep", owner="shared",
                    rationale="Pure data conversion", consumers="decode", pending_consumers="0",
                    duplicates="0", dependencies="0", peers="-", tests="T1", evidence="review.md",
                    commit="fefb1b58", opportunity="-", optimized="0", pending="-")
        data.update(changes)
        return data

    def test_missing_and_early_optimization(self):
        report = phases.audit([self.a, self.b], [self.record(optimized="1")])
        self.assertEqual(report["issues"]["missing"], [self.b])
        self.assertIn("premature", report["issues"])
        self.assertFalse(report["ready"])

    def test_revisit_and_shift_cannot_inflate_progress(self):
        alias = self.a.replace("11:", "14:")
        report = phases.audit([self.a], [self.record(), self.record(id=alias)], {alias: self.a})
        self.assertEqual(report["originals"], 1)
        self.assertEqual(report["issues"]["duplicate_id"], [self.a])
        self.assertFalse(report["ready"])

    def test_move_requires_receipts_and_coordination(self):
        report = phases.audit([self.a], [self.record(decision="move", current="core/b.rs#3:1#read",
            owner="core", rationale="-", tests="-", evidence="-", pending_consumers="1",
            dependencies="1", duplicates="2", commit="-")])
        for key in ("rationale", "tests", "evidence", "pending_consumers", "duplicates",
                    "dependencies", "commit", "peers"):
            self.assertIn(key, report["issues"])

    def test_many_to_one_and_created_are_separate(self):
        c = "core/c.rs#8:1#read"
        rows = [self.record(id=i, current=c, owner="core", decision="merge", peers="core,shared")
                for i in (self.a, self.b)]
        rows.append(self.record(id="shared/d.rs#1:1#extra", current="shared/d.rs#1:1#extra", decision="create"))
        report = phases.audit([self.a, self.b], rows)
        self.assertEqual((report["originals"], report["created"], report["decisions"]), (2, 1, 2))
        self.assertTrue(report["ready"])
        rows[1]["decision"] = "move"
        rows[0]["decision"] = "move"
        self.assertIn("collision", phases.audit([self.a, self.b], rows)["issues"])

    def test_unknown_is_not_a_new_method(self):
        report = phases.audit([self.a], [self.record(id=self.b)])
        self.assertIn("unknown", report["issues"])
        self.assertEqual(report["created"], 0)
        self.assertFalse(phases.audit([], [])["ready"])

    def test_transfer_index_preserves_sources_and_pending_creations(self):
        target = "core/services/configuration.rs#8:1#read"
        alias = self.a.replace("11:", "14:")
        origins = [self.record(id=i, current=target, owner="core", decision="merge",
                               consumers=who, peers="core,shared", pending=reason)
                   for i, who, reason in [(alias, "decoder", "peer review"), (self.b, "view", "-")]]
        created = self.record(id=target, current=target, owner="core", decision="create",
                              pending="check receipt")
        report = phases.audit([self.a, self.b], [*origins, created, origins[0]], {alias: self.a})
        self.assertEqual(report["pending_rows"], {"originals": 1, "created": 1})
        self.assertEqual(report["groups"]["shared"]["pending_originals"], 1)
        self.assertEqual(report["groups"]["core"]["pending_created"], 1)
        self.assertEqual(list(report["declared_transfers"]), [target])
        transfers = report["declared_transfers"][target]
        self.assertEqual([(row["id"], row["consumers"]) for row in transfers],
                         [(self.a, "decoder"), (self.b, "view")])
        self.assertEqual(transfers[0]["pending"], "peer review")
        self.assertEqual(transfers[1]["commit"], "fefb1b58")
        self.assertIn("duplicate_id", report["issues"])
        self.assertFalse(report["ready"])

    def test_unresolved_and_invalid_origins_are_not_transfers(self):
        report = phases.audit([self.a, self.b], [
            self.record(decision="pending", pending="owner missing"),
            self.record(id=self.b, decision="invalid")])
        self.assertEqual(report["pending_rows"], {"originals": 1, "created": 0})
        self.assertEqual(report["issues"]["missing"], [self.b])
        self.assertEqual(report["issues"]["unknown"], [self.b])
        self.assertEqual(report["declared_transfers"], {})
        self.assertEqual(report["decisions"], 0)
        self.assertFalse(report["ready"])

    def test_all_phase_questions_are_required_even_after_a_green_audit(self):
        with self.assertRaises(ValueError):
            phases.require_questions({"G02": {}})
        with self.assertRaises(ValueError):
            phases.require_questions({f"G{i:02}": {} for i in range(2, 7)})
        phases.require_questions({f"G{i:02}": {"scope": "campaign", "check": "phases"}
                                  for i in range(2, 7)})

    def test_missing_baseline_and_false_migration(self):
        invalid = phases.audit([self.a, self.a], [self.record(decision="move")])
        self.assertIn("duplicate_origin", invalid["issues"])
        self.assertIn("unchanged_move", invalid["issues"])
        self.assertIn("pending", phases.audit([self.a], [self.record(pending="review")])["issues"])

    def test_original_identity_set_is_immutable(self):
        original = phases.identity_digest([self.a, self.b])
        self.assertEqual(original, phases.identity_digest([self.b, self.a]))
        self.assertNotEqual(original, phases.identity_digest([self.a, self.a]))
        self.assertNotEqual(original, phases.identity_digest([self.a]))

    def test_method_location_is_compared_to_inspector_not_substrings(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            folder = root / "docs/research/reconstrucao/indices"
            folder.mkdir(parents=True)
            (folder / "posicoes_onda2.tsv").write_text("file\tmethod\twave2\toriginal\n")
            (folder / "revisoes.tsv").write_text("file\torigin\tmethod\nshared/a.rs\t11:2\tread\n")
            path = folder / "fase_shared.tsv"
            def report(receipt, **changes):
                row = self.record(**changes)
                path.write_text("\t".join(phases.FIELDS) + "\n" +
                                "\t".join(row[f] for f in phases.FIELDS) + "\n")
                return phases.report(root, receipt, expected_ids=phases.identity_digest([self.a]))

            self.assertTrue(report({self.a})["ready"])
            for bad in (self.a + "_stream", self.a.replace(":2#", ":88#")):
                check = report({bad})
                self.assertIn("recheck_location", check["issues"])
                self.assertIn("unmapped_current", check["issues"])
            self.assertIn("still_present", report({self.a}, decision="remove", current="-")["issues"])
            self.assertIn("unreported_move", report({self.b}, current=self.b)["issues"])
            self.assertIn("no_receipt", report(None)["issues"])
            self.assertFalse(report({self.a}, pending="review")["ready"])
            pending = report({self.a}, decision="pending")
            self.assertIn("pending", pending["issues"])
            self.assertNotIn("unmapped_current", pending["issues"])

    def test_removed_homonym_is_distinct_from_another_implementation(self):
        other = self.a.replace("11:", "26:")
        rows = [self.record(decision="remove", current="-"), self.record(id=other, current=other)]
        issues = {}
        phases.reconcile(rows, {other}, issues)
        self.assertEqual(issues, {})
        phases.reconcile(rows, {self.a, other}, issues)
        self.assertIn("still_present", issues)
