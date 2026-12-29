"""Review synthetic sites without launching the analyzer or touching production sources."""
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import tempfile
import unittest

from tools.architecture import site_catalog, site_operations


SOURCE = b"fn caller(){a();b();p();}\nfn helper(){c();}\n"
RECEIPT = (f"site-run\t1\tlib\ttelemetry\nsite-file\tsrc/lib.rs\t{len(SOURCE)}\t\n"
           "site-body\tsrc/lib.rs\t1:4\tcaller\t1:25\tfn\t-\n"
           "site-body\tsrc/lib.rs\t2:4\thelper\t2:17\tfn\t-\n"
           "site-call\tsrc/lib.rs\t1:4\tcaller\t1:13\ttimed\tlaunch.room\tspan\tdirect\n"
           "site-call\tsrc/lib.rs\t1:4\tcaller\t1:17\ttimed_bytes\timages.read\tspan\tbranch\n"
           "site-call\tsrc/lib.rs\t1:4\tcaller\t1:21\tmark\tprocess.main\tpoint\tdirect\n"
           "site-call\tsrc/lib.rs\t2:4\thelper\t2:13\ttimed\tlaunch.select\tspan\tclosure\n"
           "site-end\t8\n").encode()


class Operations(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.review = self.root / "manual.json"
        self.report = site_catalog.inspect({"src/lib.rs": SOURCE}, "lib", ("telemetry",), RECEIPT)
        self.variant = {k:self.report[k] for k in ("target", "features", "receipt", "sources")}
        self.rows = []
        for body in self.report["bodies"]:
            identity = {k:body[k] for k in ("file", "origin", "owner")}
            for call in body["calls"]:
                self.rows.append(dict(**identity, **call, operation=call["label"],
                                      metric="occurrence" if call["method"] == "mark" else "elapsed",
                                      scope="authorized work", frequency="once per dispatch",
                                      volume="known bytes", dependencies=[]))
        self.dependency = dict(file="src/lib.rs", origin="2:4", owner="helper",
                               scope="invocation from caller", alternatives="separate entry",
                               coverage="bounded")
        (self.root / "raw").write_bytes(b"synthetic control")

    def write(self, rows, variant=None):
        variant = self.variant if variant is None else variant
        operations = []
        for index, row in enumerate(rows):
            payload = json.dumps(dict(version=1, **variant, call=row), sort_keys=True,
                                 separators=(",", ":")).encode()
            witness = dict(version=1, binding=sha256(payload).hexdigest(), control="synthetic",
                           finding="one callback", artifact="raw",
                           sha256=sha256(b"synthetic control").hexdigest())
            filename = f"review-{index}.json"
            (self.root / filename).write_text(json.dumps(witness))
            operations.append(dict(call=row, witness=filename))
        self.review.write_text(json.dumps(dict(version=1, **variant, operations=operations)))

    def inspect(self, rows, variant=None):
        self.write(rows, variant)
        return site_operations.inspect(self.report, self.review)

    def test_binding(self):
        expected = deepcopy(self.report)
        self.assertEqual(site_operations.inspect(self.report, None)["pending"], 4)
        partial = self.inspect(self.rows[:1])
        self.assertEqual(partial["pending"], 3)
        self.assertFalse(partial["complete"])
        self.assertEqual(self.inspect([])["pending"], 4)
        report = self.inspect(self.rows)
        self.assertEqual((report["elapsed"], report["occurrences"], report["pending"]), (3, 1, 0))
        self.assertFalse(report["complete"])
        self.assertEqual(self.report, expected)
        decisions = [dict(file=b["file"], origin=b["origin"], owner=b["owner"], status="direct",
                          operation="dispatch", frequency="per call", volume="arguments",
                          dependencies="fixture", reason="scope", proof="raw",
                          proof_sha256=sha256(b"synthetic control").hexdigest())
                     for b in self.report["bodies"]]
        ledger = self.root / "cat7.json"
        ledger.write_text(json.dumps(dict(version=1, variants=[dict(self.variant, decisions=decisions)])))
        entry = site_catalog.load(ledger)[("lib", ("telemetry",))]
        self.report = site_catalog.inspect({"src/lib.rs": SOURCE}, "lib", ("telemetry",), RECEIPT, entry)
        self.assertTrue(self.inspect(self.rows)["complete"])
        self.assertFalse(self.inspect(self.rows[:2])["complete"])
        self.assertFalse(self.inspect([dict(self.rows[0], dependencies=[
            dict(self.dependency, coverage="partial")]), *self.rows[1:]])["complete"])
        with self.assertRaises(ValueError):
            self.inspect(self.rows + [dict(self.rows[0], operation="another")])
        for field, value in [("place", "1:17"), ("owner", "helper"), ("context", "closure"),
                             ("label", "launch.select"), ("method", "mark"), ("measure", "point"),
                             ("operation", " "), ("file", "src/main.rs")]:
            with self.subTest(field=field), self.assertRaises(ValueError):
                self.inspect([dict(self.rows[0], **{field:value})])
        with self.assertRaises(ValueError):
            self.inspect([dict(self.rows[2], metric="elapsed")])
        for field, value in [("target", "bin"), ("features", []), ("receipt", "a"*64),
                             ("sources", "0"*64)]:
            with self.subTest(field=field), self.assertRaises(ValueError):
                self.inspect(self.rows, dict(self.variant, **{field:value}))
        self.report["bodies"][0]["calls"][1]["label"] = "launch.room"
        with self.assertRaises(ValueError):
            self.inspect([self.rows[0]])

    def test_macro_pending(self):
        data = RECEIPT.replace(b"span\tbranch", b"span\tmacro-arg,branch").replace(
            b"point\tdirect", b"point\tclosure,macro-arg")
        self.report = site_catalog.inspect({"src/lib.rs": SOURCE}, "lib", ("telemetry",), data)
        self.variant["receipt"] = self.report["receipt"]
        self.rows[1]["context"] = "macro-arg,branch"
        self.rows[2]["context"] = "closure,macro-arg"
        for candidate in self.rows[1:3]:
            with self.subTest(method=candidate["method"]), self.assertRaises(ValueError):
                self.inspect([candidate])
            with self.assertRaises(ValueError):
                self.inspect([dict(candidate, context="direct")])
        result = self.inspect([self.rows[0], self.rows[3]])
        self.assertEqual(result["pending"], 2)
        self.assertEqual(result["elapsed"], 2)
        self.assertEqual(result["occurrences"], 0)
        self.assertFalse(result["complete"])
        self.assertTrue(all("macro-arg" in call["context"] for call in result["unassigned"]))

    def test_witness(self):
        self.write(self.rows)
        for field in ("operation", "frequency", "volume", "scope"):
            edited = json.loads(self.review.read_bytes())
            edited["operations"][0]["call"][field] = "changed"
            self.review.write_text(json.dumps(edited))
            with self.subTest(field=field), self.assertRaises(ValueError):
                site_operations.inspect(self.report, self.review)
            self.write(self.rows)
        edited = json.loads(self.review.read_bytes())
        for invalid in ("../raw", "missing", "manual.json", "review-1.json"):
            edited["operations"][0]["witness"] = invalid
            self.review.write_text(json.dumps(edited))
            with self.assertRaises(ValueError):
                site_operations.inspect(self.report, self.review)
        self.write(self.rows)
        raw = self.root / "raw"
        raw.write_bytes(b"simulated control")
        with self.assertRaises(ValueError):
            site_operations.inspect(self.report, self.review)
        raw.rename(self.root / "copy")
        (self.root / "copy").write_bytes(b"synthetic control")
        raw.symlink_to("copy")
        with self.assertRaises(ValueError):
            site_operations.inspect(self.report, self.review)

    def test_dependencies(self):
        dep = self.dependency
        self.rows[0]["dependencies"] = [dep]
        result = self.inspect(self.rows)
        self.assertEqual(result["dependencies"], 1)
        self.assertEqual(result["elapsed"], 3)
        self.assertFalse(result["complete"])
        for edge in (dict(dep, origin="3:4"), dict(dep, owner="other"), dict(dep, scope=""),
                     dict(dep, alternatives="-"), dict(dep, coverage="full")):
            with self.assertRaises(ValueError):
                self.inspect([dict(self.rows[0], dependencies=[edge])])
        with self.assertRaises(ValueError):
            self.inspect([dict(self.rows[0], dependencies=[dep, dep])])
        with self.assertRaises(ValueError):
            self.inspect([dict(self.rows[2], dependencies=[dep])])
        cycle = dict(dep, owner="caller", origin="1:4")
        with self.assertRaises(ValueError):
            self.inspect([self.rows[0], dict(self.rows[3], dependencies=[cycle])])
        dep["coverage"] = "partial"
        self.assertEqual(self.inspect(self.rows)["partial"], 1)
