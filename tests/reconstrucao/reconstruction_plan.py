"""A private invented inventory. No module in it may be imported."""
from copy import deepcopy
from hashlib import sha256
from pathlib import Path
import tempfile
import unittest

from tools.architecture.reconstruction_plan import fingerprint, prepare, readiness


class StaticPlan(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.manifest = "tests/reconstrucao/cases.tsv"
        self.module = "tests/reconstrucao/example.py"
        self.fixture = "tests/fixtures/generated.bin"
        self.rust = "src/inert.rs"
        self.inputs = {
            self.manifest: b"id\ttarget\tname\tfeatures\n"
                b"P\tpython\ttests.reconstrucao.example.Sample.test_value\t-\n"
                b"A\tlib\tmod1::reconstrucao::a\tfoo,bar\n"
                b"B\tlib\tmod1::reconstrucao::b\tbar,foo\n"
                b"C\tlib\tmod1::reconstrucao::c\t-\n",
            self.module: b"import unittest\nraise RuntimeError('no dispatch')\n"
                b"class Sample(unittest.TestCase):\n    def test_value(self): pass\n",
            "tools/architecture/diagnostic_methods.tsv": b"id\tname\tsha256\tnote\treason\n",
            self.fixture: bytes([1, 2, 255]),
            self.rust: b"fn a() {}\nfn b() {}\nfn c() {}\n",
        }
        for path, data in self.inputs.items():
            file = self.root / path
            file.parent.mkdir(exist_ok=True, parents=True)
            file.write_bytes(data)
        self.snapshot = dict(revision="1"*40, local=[self.fixture],
                             files={k: sha256(v).hexdigest() for k, v in self.inputs.items()})
        self.rows = [
            dict(id=key, group="demo", needs=needs, tools=tools,
                 inputs=[self.fixture] if key in ("P", "B") else [],
                 timeout_s=5, scratch_bytes=1000, oracle="single_pass", fatal=None,
                 rust=[self.rust, index] if index else None)
            for index, (key, needs, tools) in enumerate([
                ("P", [], ["python"]), ("A", ["P"], ["rust"]), ("B", ["A"], []), ("C", [], [])])]
        self.spec = dict(snapshot_sha256=fingerprint(self.snapshot), cases=self.rows)

    def prepare(self):
        return prepare(self.root, self.spec, snapshot=self.snapshot)

    def reject(self, row, **changes):
        spec = deepcopy(self.spec)
        spec["cases"][row].update(changes)
        with self.assertRaises(ValueError):
            prepare(self.root, spec, snapshot=self.snapshot)

    def test_catalog(self):
        plan = self.prepare()
        self.assertEqual(set(plan["cases"]), set("PABC"))
        self.assertEqual(plan["cases"]["P"]["line"], 4)
        self.assertEqual(plan["cases"]["P"]["source"], self.module)
        self.assertEqual(plan["cases"]["A"]["line"], 1)
        self.assertEqual(plan["rust_groups"], {("lib", ("bar", "foo")): ["A", "B"], ("lib", ()): ["C"]})
        for invalid in ("A", "extra"):
            self.reject(0, id=invalid)
        self.reject(1, rust=None)
        self.reject(1, rust=[self.rust, 4])
        self.reject(0, rust=[self.rust, 1])
        self.snapshot["revision"] = "2"*40
        with self.assertRaises(ValueError):
            self.prepare()
        self.snapshot["revision"] = "1"*40
        self.snapshot["local"] = []
        with self.assertRaises(ValueError):
            self.prepare()
        self.snapshot["local"] = [self.fixture]
        self.rows.pop()
        with self.assertRaises(ValueError):
            self.prepare()

    def test_dependencies(self):
        self.rows.reverse()
        plan = self.prepare()
        order = plan["order"]
        self.assertLess(order.index("P"), order.index("A"))
        self.assertLess(order.index("A"), order.index("B"))
        self.assertEqual(readiness(plan, {}, {"python", "rust"}),
                         dict(P="ready", A="waiting", B="waiting", C="ready"))
        self.assertEqual(readiness(plan, {"P": "failed"}, {"rust", "python"}),
                         dict(P="failed", A="blocked", B="blocked", C="ready"))
        self.assertEqual(readiness(plan, {"P": "passed"}, {"python"})["B"], "blocked")
        self.assertEqual(readiness(plan, {"P": "passed"}, {"python", "rust"})["A"], "ready")
        for states in [{"A": "passed"}, {"P": "ok"}, {"unknown": "passed"}]:
            with self.assertRaises(ValueError):
                readiness(plan, states, {"python", "rust"})
        for edges in (["P"], ["B"], ["C", "C"], ["missing"]):
            self.reject(3, needs=edges)

    def test_inputs(self):
        self.assertEqual(self.prepare()["snapshot_sha256"], self.spec["snapshot_sha256"])
        for path in (self.module, self.rust, self.fixture, self.manifest):
            file = self.root / path
            file.write_bytes(self.inputs[path]+b"\n")
            with self.assertRaises(ValueError):
                self.prepare()
            file.write_bytes(self.inputs[path])
        for invalid in ("unknown", "../other", "/tmp/example", "tests/../src/inert.rs"):
            self.reject(0, inputs=[invalid])
        self.reject(0, inputs=[self.fixture]*2)
        file = self.root / self.fixture
        other = file.with_suffix(".bak")
        file.rename(other)
        file.symlink_to(other)
        with self.assertRaises(ValueError):
            self.prepare()
        file.unlink()
        other.rename(file)
        self.rows[0]["inputs"] = []
        self.reject(2, inputs=[])
        del self.snapshot["files"][self.module]
        self.spec["snapshot_sha256"] = fingerprint(self.snapshot)
        with self.assertRaises(ValueError):
            self.prepare()

    def test_oracles(self):
        self.assertEqual(self.prepare()["expected"], {})
        self.rows[0].update(oracle="negative", fatal=["stderr", "Fatal signal 11 (demo)", 1])
        self.assertEqual(self.prepare()["expected"], {"P": ("stderr", b"Fatal signal 11 (demo)", 1)})
        self.reject(1, oracle="negative", fatal=["stderr", "SIGBUS", 1])
        for invalid in (None, ["stdout", ".*", 1], ["stdout", "SIGBUS SIGILL", 1],
                        ["stderr", "SIGBUS", 0], ["stderr", "SIGBUS", True]):
            self.reject(0, fatal=invalid)
        for invalid in [dict(oracle="single_pass"), dict(oracle=""), dict(timeout_s=0),
                        dict(timeout_s=True), dict(scratch_bytes=-1), dict(group="-"),
                        dict(tools=["a", "a"]), dict(command="shell")]:
            self.reject(0, **invalid)
