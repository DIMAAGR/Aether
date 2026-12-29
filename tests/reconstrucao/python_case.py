"""The adapter is exercised only on invented modules in private directories."""
import json
import os
from pathlib import Path
import tempfile
import unittest

from tools.architecture.python_case import PythonCases


PREFIX = "tests.reconstrucao.synthetic.Sample."
ENTRY = "id\ttarget\tname\tfeatures\n"
HEAD = """import os
import unittest
from .helper import value
class Sample(unittest.TestCase):
"""


class PythonAdapter(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.tests = self.root / "tests/reconstrucao"
        self.tools = self.root / "tools/architecture"
        self.tests.mkdir(parents=True)
        self.tools.mkdir(parents=True)
        (self.tools / "diagnostic_methods.tsv").write_text("id\tname\tsha256\tnote\treason\n")
        (self.tests / "helper.py").write_text("value = 42\n")
        self.module = self.tests / "synthetic.py"
        self.manifest = self.tests / "cases.tsv"

    def prepare(self, code, names, expected=None):
        self.module.write_text(HEAD + code)
        lines = [f"{n}\tpython\t{PREFIX}test_{n}\t-\n" for n in names]
        self.manifest.write_text(ENTRY + "".join(lines) + "Rust\tlib\tm::reconstrucao::t\t-\n")
        return PythonCases(self.root, expected=expected)

    def test_selection(self):
        runner = self.prepare("""
    def test_one(self):
        self.assertEqual(value, 42)
        os.write(1, str(os.getpid()).encode()+bytes([255]))
        os.write(2, bytes([254]))
    def test_other(self):
        open('unwanted', 'w').close()
""", ["one", "other"])
        out = self.root / "attempt"
        result = runner.run("one", out, timeout=10)
        self.assertEqual(result["status"], "passed")
        self.assertEqual(result["returncode"], 0)
        self.assertEqual(json.loads((out / "result.json").read_bytes()), result)
        self.assertEqual(result["name"], PREFIX + "test_one")
        self.assertEqual((out / "stdout.log").read_bytes(), str(result["pid"]).encode()+b"\xff")
        self.assertIn(b"\xfe", (out / "stderr.log").read_bytes())
        self.assertNotEqual(result["pid"], os.getpid())
        self.assertFalse((self.root / "unwanted").exists())
        with self.assertRaises(FileExistsError):
            runner.run("one", out, timeout=10)
        for key in ("missing", "Rust", PREFIX + "test_other", "../one"):
            with self.assertRaises(ValueError):
                runner.run(key, self.root / "absent", timeout=10)
        original = self.module.read_bytes()
        self.module.write_bytes(original.replace(b"42", b"41"))
        with self.assertRaises(ValueError):
            runner.run("one", self.root / "drift", timeout=10)
        self.module.write_bytes(original)
        self.manifest.write_text(self.manifest.read_text().replace("Rust", "Changed"))
        with self.assertRaises(ValueError):
            runner.run("one", self.root / "changed", timeout=10)
        swapped = self.prepare("""
    def test_named(self): pass
    def alternate(self): open('wrong-body', 'w').close()
Sample.test_named = Sample.alternate
""", ["named"])
        self.assertEqual(swapped.run("named", self.root / "swapped", timeout=10)["status"], "failed")
        self.assertFalse((self.root / "wrong-body").exists())
        tool = self.tools / "test_adapter.py"
        tool.write_text("""import unittest
from tests.reconstrucao.helper import value
class Local(unittest.TestCase):
    def test_helper(self): self.assertEqual(value, 42)
""")
        with self.manifest.open("a") as stream:
            stream.write("tool\tpython\ttools.architecture.test_adapter.Local.test_helper\t-\n")
        self.assertEqual(PythonCases(self.root).run("tool", self.root / "tool", timeout=10)["status"], "passed")

    def test_outcomes(self):
        statuses = dict(ok="passed", skipped="skipped", bad="failed", failed="failed",
                        expected="failed", unexpected="failed", forged="failed", subskip="skipped")
        runner = self.prepare("""
    def test_ok(self):
        for i in range(2):
            with self.subTest(number=i): self.assertEqual(i,i)
    def test_skipped(self): self.skipTest("requires other platform")
    def test_bad(self): raise ValueError("fixture")
    def test_failed(self):
        with self.subTest(mode=2): self.fail("inner failure")
    @unittest.expectedFailure
    def test_expected(self): self.fail()
    @unittest.expectedFailure
    def test_unexpected(self): pass
    def test_forged(self):
        os.write(2, b"Ran 1 test in 0.001s\\nOK\\n")
        os._exit(0)
    def test_subskip(self):
        with self.subTest(mode=1): self.skipTest('not available')
""", statuses)
        for name, status in statuses.items():
            with self.subTest(name=name):
                result = runner.run(name, self.root / name, timeout=10)
                self.assertEqual(result["status"], status)
                if name == "forged":
                    self.assertEqual(result["returncode"], 0)
                if name in ("bad", "failed"):
                    self.assertNotEqual(result["returncode"], 0)

    def test_fatal(self):
        statuses = dict(positive="failed", expected="passed", extra="failed",
                        other="failed", absent="failed", stdout="failed",
                        changed="failed", crash="failed", late="failed")
        line = b"Fatal signal 11 (fixture)"
        expected = {k: ("stderr", line, 1) for k in statuses if k != "positive"}
        code = """
    def test_positive(self): os.write(1,b'JNI DETECTED ERROR\\n')
    def test_expected(self): os.write(2,LINE)
    def test_extra(self): os.write(2,LINE*2)
    def test_other(self): os.write(2,LINE+b'SIGSEGV\\n')
    def test_absent(self): pass
    def test_stdout(self): os.write(1,LINE)
    def test_changed(self): os.write(2,b'x'+LINE)
    def test_crash(self):
        os.write(2,LINE)
        os._exit(4)
    def test_late(self):
        import atexit
        os.write(2,LINE)
        atexit.register(os._exit,5)
""".replace("LINE", repr(line + b"\n"))
        runner = self.prepare(code, statuses, expected)
        expected.clear()
        for name, status in statuses.items():
            with self.subTest(name=name):
                result = runner.run(name, self.root / name, timeout=10)
                self.assertEqual(result["status"], status)
                if name == "positive":
                    self.assertEqual(result["returncode"], 0)
                if name == "late":
                    self.assertEqual(result["returncode"], 5)
        for contract in [("output", line, 1), ("stderr", b".*", 1),
                         ("stderr", line + b" SIGABRT", 1), ("stderr", line, 0)]:
            with self.assertRaises(ValueError):
                PythonCases(self.root, expected={"expected": contract})

    def test_timeout(self):
        runner = self.prepare("""
    def test_wait(self):
        import time
        self.assertEqual(os.getsid(0), os.getpid())
        os.write(1,b"entered")
        time.sleep(15)
""", ["wait"])
        for bad in (0, -1, float("inf"), float("nan")):
            with self.assertRaises(ValueError):
                runner.run("wait", self.root / "invalid", timeout=bad)
        result = runner.run("wait", self.root / "timeout", timeout=1)
        self.assertEqual(result["status"], "timeout")
        self.assertLess(result["returncode"], 0)
        self.assertEqual((self.root / "timeout/stdout.log").read_bytes(), b"entered")
