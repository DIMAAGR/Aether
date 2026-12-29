"""Only a fabricated catalog and private attempt directories."""
from hashlib import sha256
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from tools.architecture.python_case import PythonCases
from tools.architecture.python_receipt import record, verify


SOURCE = b"""import unittest, os
class Example(unittest.TestCase):
    def test_good(self):
        os.write(1, b'out\\xff')
        os.write(2, b'err\\xfe')
        with self.subTest(value=1): self.assertTrue(True)
    def test_skip(self): self.skipTest("not here")
    def test_failure(self):
        with self.subTest(value=2): self.fail("subtest")
    def test_error(self): raise RuntimeError("fixture")
    def test_fatal(self): os.write(1, b'SIGBUS only\\n')
    def test_abort(self):
        os.write(1, b'partial')
        os.write(2, b'OK\\n')
        os._exit(3)
    def test_wait(self):
        import time
        os.write(1, b'entered')
        os.write(2, b'waiting')
        time.sleep(20)
    def test_changed(self):
        from pathlib import Path
        Path(__file__).write_bytes(b'changed')
"""


class PythonReceipt(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()
        self.module = self.root / "tests/reconstrucao/fake.py"
        self.module.parent.mkdir(parents=True)
        self.module.write_bytes(SOURCE)
        self.diagnostics = self.root / "tools/architecture/diagnostic_methods.tsv"
        self.diagnostics.parent.mkdir(parents=True)
        self.diagnostics.write_text("id\tname\tsha256\tnote\treason\n")
        self.manifest = self.module.with_name("cases.tsv")
        self.manifest.write_text("id\ttarget\tname\tfeatures\n" + "".join(
            f"{i}\tpython\ttests.reconstrucao.fake.Example.test_{i}\t-\n"
            for i in ("good", "skip", "failure", "error", "fatal", "abort", "wait", "changed")))
        self.adapter = PythonCases(self.root)

    def test_sealed(self):
        folder = self.root / "one"
        with patch.object(self.adapter, "run", wraps=self.adapter.run) as run:
            result, digest = record(self.adapter, "good", folder, timeout=10)
            self.assertEqual(result["status"], "passed")
            self.assertEqual(verify(self.adapter, "good", folder, digest), result)
            self.assertEqual(verify(self.adapter, "good", folder, digest), result)
            with self.assertRaises(FileExistsError):
                record(self.adapter, "good", folder, timeout=10)
            with self.assertRaises(ValueError):
                record(self.adapter, "absent", self.root / "absent", timeout=10)
            self.assertEqual(run.call_count, 1)
        self.assertFalse((self.root / "absent").exists())
        self.assertEqual(digest, sha256((folder / "receipt.json").read_bytes()).hexdigest())
        start = json.loads((folder / "start.json").read_bytes())
        self.assertEqual(start["id"], "good")
        self.assertEqual(start["method"]["line"], 3)
        self.assertEqual(start["method"]["module_sha256"], sha256(SOURCE).hexdigest())
        self.assertLessEqual(start["started_ns"], result["finished_ns"])
        child = folder / "case"
        self.assertEqual((child / "stdout.log").read_bytes(), b"out\xff")
        self.assertIn(b"err\xfe", (child / "stderr.log").read_bytes())
        events = json.loads((child / "unittest.json").read_bytes())
        self.assertEqual(events["count"], 1)
        for event in ("started", "stopped", "successes"):
            self.assertEqual(events[event], [start["method"]["name"]])
        self.assertEqual(result["causes"], [])

    def test_outcomes(self):
        for name, status, cause in [("skip","skipped","skipped"), ("failure","failed","failures"),
                                    ("error","failed","errors"), ("fatal","failed","diagnostics")]:
            with self.subTest(case=name):
                folder = self.root / name
                result, digest = record(self.adapter, name, folder, timeout=10)
                self.assertEqual(result["status"], status)
                self.assertIn(cause, result["causes"])
                self.assertEqual(verify(self.adapter, name, folder, digest), result)
                if name in ("fatal", "skip"):
                    self.assertEqual(result["returncode"], 0)
        control = PythonCases(self.root, expected={"fatal": ("stdout", b"SIGBUS only", 1)})
        folder = self.root / "declared"
        result, digest = record(control, "fatal", folder, timeout=10)
        self.assertEqual(result["status"], "passed")
        self.assertEqual(verify(control, "fatal", folder, digest), result)
        with self.assertRaises(ValueError):
            verify(self.adapter, "fatal", folder, digest)

    def test_partial(self):
        for name, out, err in [("abort", b"partial", b"OK\n"), ("wait", b"entered", b"waiting")]:
            folder = self.root / name
            result, digest = record(self.adapter, name, folder, timeout=1 if name=="wait" else 10)
            self.assertEqual(result["status"], "timeout" if name=="wait" else "failed")
            self.assertIn("missing-unittest", result["causes"])
            if name == "wait":
                self.assertLess(result["returncode"], 0)
                self.assertIn("timeout", result["causes"])
            else:
                self.assertEqual(result["returncode"], 3)
            self.assertEqual((folder / "case/stdout.log").read_bytes(), out)
            self.assertEqual((folder / "case/stderr.log").read_bytes(), err)
            self.assertEqual(verify(self.adapter, name, folder, digest), result)
        folder = self.root / "broken"
        with patch.object(self.adapter, "run", side_effect=OSError("unavailable")):
            result, digest = record(self.adapter, "good", folder, timeout=10)
        self.assertEqual(result["status"], "failed")
        self.assertIsNone(result["returncode"])
        self.assertIn("infrastructure", result["causes"])
        self.assertEqual(verify(self.adapter, "good", folder, digest), result)
        def storage_failure(key, child, *, timeout):
            child.mkdir()
            (child / "stdout.log").write_bytes(b"partial output")
            raise OSError(28, "fixture: no space")

        folder = self.root / "io_error"
        with patch.object(self.adapter, "run", side_effect=storage_failure):
            result, digest = record(self.adapter, "good", folder, timeout=10)
        self.assertEqual(result["errno"], 28)
        self.assertIsNone(result["returncode"])
        self.assertEqual(result["files"]["case/stdout.log"]["size"], 14)
        self.assertNotIn("case/stderr.log", result["files"])
        self.assertEqual(verify(self.adapter, "good", folder, digest), result)

    def test_integrity(self):
        folder = self.root / "sealed"
        result, digest = record(self.adapter, "good", folder, timeout=10)
        self.assertEqual(result["status"], "passed")
        for key, seal in [("good", "0"*64), ("error", digest)]:
            with self.assertRaises(ValueError):
                verify(self.adapter, key, folder, seal)
        for path in [self.manifest, self.module, self.diagnostics, folder / "start.json",
                     folder / "receipt.json", *(folder / "case").iterdir()]:
            with self.subTest(name=path.name):
                raw = path.read_bytes()
                path.write_bytes(b"X" + raw[1:])
                with self.assertRaises(ValueError):
                    verify(self.adapter, "good", folder, digest)
                path.write_bytes(raw)
        out = folder / "case/stdout.log"
        raw = out.read_bytes()
        out.write_bytes(raw[:-1])
        with self.assertRaises(ValueError):
            verify(self.adapter, "good", folder, digest)
        out.write_bytes(raw)
        linked = self.root / "same-bytes"
        out.rename(linked)
        out.symlink_to(linked)
        with self.assertRaises(ValueError):
            verify(self.adapter, "good", folder, digest)
        changed, _ = record(self.adapter, "changed", self.root / "mutated", timeout=10)
        self.assertEqual(changed["status"], "failed")
        self.assertEqual(changed["returncode"], 0)
        self.assertIn("source-drift", changed["causes"])
