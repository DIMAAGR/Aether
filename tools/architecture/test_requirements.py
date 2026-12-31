"""Focused checks for the incremental path, independent of runtime builds."""
import hashlib
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from tools.architecture import requirements as req


class Requirements(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.source = "src/core/services/task.rs"
        self.other = "src/core/app/start.rs"
        for name in (self.source, self.other):
            path = self.root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text("fn run() { worker.join(); }\n")
        self.catalog = Path(req.__file__).with_suffix(".tsv").read_text()

    def test_catalog(self):
        self.assertGreaterEqual(len(req.catalog(self.catalog, self.catalog)), 34)
        for changed in (self.catalog.replace("Preservar seis raízes", "Aceitar tudo"),
                        self.catalog.rsplit("\n", 2)[0], self.catalog + self.catalog.splitlines()[1]):
            with self.assertRaises(ValueError):
                req.catalog(changed, self.catalog)

    def test_roots(self):
        self.assertEqual(req.unexpected([self.source, "src/core/mod.rs"]), [])
        self.assertEqual(req.unexpected(["src/core/events/mod.rs", "src/core/new.rs"]),
                         ["events", "new.rs"])

    def test_policy(self):
        rules = Path("RULES.md").read_text()
        rows = ["owner\tallowed", "core/constants\tshared", "core/contracts\tshared",
                "core/foundation\tshared", "core/domain\tshared", "core/services\tshared"]
        policy = "\n".join(rows)
        self.assertEqual(req.excess(rules, policy), [])
        self.assertEqual(req.excess(rules, policy + ",core/domain"), ["core/services -> core/domain"])
        with self.assertRaises(ValueError):
            req.excess("", policy)

    def test_selection(self):
        tags = req.tags(self.source, "fn start() { worker.join(); }", "start")
        self.assertIn("concurrency", tags)
        self.assertNotIn("message", tags)
        self.assertIn("campaign", req.tags("tasks/241.md", "", ""))
        self.assertIn("resource", req.tags("src/platforms/file.rs", "fn close(fd: RawFd) {}", "close"))

    def test_context(self):
        peers = [self.other]
        def key():
            return req.context_key(self.root, self.source, peers, "v1")
        original = key()
        (self.root / "unrelated").write_text("ignore")
        self.assertEqual(original, key())
        (self.root / self.other).write_text("fn start() {}")
        self.assertNotEqual(original, key())
        self.assertNotEqual(key(), req.context_key(self.root, self.source, [], "v1"))
        self.assertNotEqual(key(), req.context_key(self.root, self.source, peers, "v2"))

    def test_response(self):
        proof = self.root / "receipt.txt"
        proof.write_text("fixture 12, two calls")
        item = dict(reason="A publicação preserva a ordem porque join aguarda o worker.",
                    line=1, receipt="receipt.txt", sha256=hashlib.sha256(proof.read_bytes()).hexdigest(),
                    context="current")
        self.assertTrue(req.supported(self.root, self.source, "current", item))
        for change in [dict(reason="já analisado"), dict(reason="sem alterações"),
                       dict(line=2), dict(context="old"), dict(receipt="../outside")]:
            self.assertFalse(req.supported(self.root, self.source, "current", item | change))
        proof.write_text("different")
        self.assertFalse(req.supported(self.root, self.source, "current", item))

    def test_unproven(self):
        checks = req.catalog(self.catalog, self.catalog)
        result = req.assess(checks, {"tree", "method"}, {"roots": [], "policy": ["excess"]})
        self.assertIn("A02a", result["satisfied"])
        self.assertIn("A06a", result["violated"])
        self.assertIn("A09", result["unproven"])
        self.assertIn("A09", result["missing"])
        self.assertNotIn("A09", result["satisfied"])
        self.assertIn("A06a", result["independent"])

    def test_graph(self):
        graph = dict(revision="head", paths=[self.source], edges=[[self.other, self.source]])
        self.assertEqual(req.neighbors(graph, "head", self.source), [self.other])
        self.assertIsNone(req.neighbors(graph, "other", self.source))
        self.assertIsNone(req.neighbors(graph, "head", self.other))

    def test_summary(self):
        checks = req.catalog(self.catalog, self.catalog)
        tree = req.assess(checks, {"tree"}, {"roots": [], "policy": ["excess"]})
        task = req.assess(checks, {"campaign"}, {})
        result = req.summary(checks, {"tree": tree, "task": task})
        self.assertEqual(result["proven"], ["A02a"])
        self.assertIn("A06a", result["violated"])
        self.assertIn("A22", result["unproven"])
        self.assertIsNone(result["consumers_migrated"])
        self.assertFalse(result["complete"])

    def test_policy_file(self):
        self.assertEqual(req.excess(Path("RULES.md").read_text(),
                                    Path("tools/architecture/policy.tsv").read_text()), [])

    def test_historical_position_does_not_split_current_method(self):
        project = Path(req.__file__).resolve().parents[2]
        for name in (req.CATALOG, "RULES.md", "tools/architecture/policy.tsv",
                     "docs/decisions/decisoes.md"):
            dest = self.root / name
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes((project / name).read_bytes())
        (self.root / self.source).write_text(
            "fn run() {\n    worker.join();\n}\nfn other() {\n    trace();\n}\n"
            "#[cfg(test)] fn fixture() { worker.join(); }\n"
        )
        rows = [
            (self.source, "1:4", "run", {"span": ((1, 1), (3, 1))}),
            (self.source, "2:4", "run", {"legacy": "relocate"}),
            (self.source, "4:4", "other", {"span": ((4, 1), (6, 1))}),
            (self.source, "5:4", "old", {"legacy": "relocate"}),
        ]
        def generate(out):
            with patch.object(req, "git", return_value=self.catalog), \
                 patch.object(req, "files", return_value=({self.source}, {self.source})), \
                 patch.object(req, "methods", return_value=rows), \
                 patch.object(req.phases, "report", return_value={"ready": False}):
                req.report(self.root, out, "baseline")
            return json.loads((out / "requirements.json").read_text())

        report = generate(self.root / "report")
        units = report["units"]
        run = units[self.source + ":1:4:run"]["applicable"]
        self.assertIn("C01", run)
        self.assertNotIn("A17", run)
        self.assertIn("A17", units[self.source + ":4:4:other"]["applicable"])
        self.assertNotIn("C01", units[self.source + ":4:4:other"]["applicable"])
        self.assertEqual(report["summary"]["relocations"], 2)
        self.assertEqual(report["summary"]["methods_in_scope"], 2)
        self.assertNotIn("C01", units[self.source + ":2:4:run"]["applicable"])
        (self.root / "tools/architecture/calls.rs").write_text("// changed inspector")
        changed = generate(self.root / "again")
        self.assertNotEqual(units[self.source]["context"], changed["units"][self.source]["context"])

    def test_spans_are_checked_before_use(self):
        self.assertNotIn("large", req.tags(self.source, "x\n" * 78 + "}", "run"))
        self.assertIn("large", req.tags(self.source, "x\n" * 79 + "}", "run"))
        rows = ["call-file\tdemo.rs\t20", "call-function\tdemo.rs\t1:4\ta\t0\t0\t0\t0"]
        span = "call-span\tdemo.rs\t1:4\t1:1\t1:8"
        self.assertEqual(req.review.inventory(rows + [span], require_spans=True)
                         ["demo.rs", "1:4"].span, ((1, 1), (1, 8)))
        for extra in ([], [span, span], [span.replace("1:8", "1:2")]):
            with self.assertRaises(ValueError):
                req.review.inventory(rows + extra, require_spans=True)
        self.assertEqual(req.fragment(["fn a(){} fn b(){}"], ((1, 1), (1, 8))), "fn a(){}")
        with self.assertRaises(ValueError):
            req.fragment(["fn a(){}"], ((1, 1), (1, 9)))

    def test_relocation_is_not_a_method(self):
        checks = req.catalog(self.catalog, self.catalog)
        unit = req.assess(checks, {"method"}, {})
        unit.update(method="gone", inventory={"legacy": "relocate"})
        counts = req.summary(checks, {"old": unit})
        self.assertEqual(counts["methods_in_scope"], 0)
        self.assertEqual(counts["relocations"], 1)

    def test_impacted(self):
        graph = dict(revision="head", paths=[self.source], edges=[[self.other, self.source]])
        self.assertEqual(req.impacted(graph, "head", {self.other}), [self.source])
        self.assertEqual(req.impacted(graph, "older", {self.other}), [])
        self.assertEqual(req.impacted(graph, "head", {"unrelated"}), [])

    def test_local_criteria(self):
        with self.assertRaises(ValueError):
            req.catalog(self.catalog.replace("implemented", "comprovado"), self.catalog)
        with self.assertRaises(ValueError):
            req.catalog(self.catalog.replace("pending", "approved"), self.catalog)
