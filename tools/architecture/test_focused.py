"""Pure runner contract. No Rust binary or test harness is launched."""

import io
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from tools.architecture import focused


class FocusedTests(unittest.TestCase):
    def test_tool_modules(self):
        for module in ("layers", "metrics"):
            self.assertTrue(focused.valid_name("tool:architecture", f"{module}::tests::aliases", "-"))
        for target in ("lib", "bin:aether", "test:reconstrucao"):
            self.assertFalse(focused.valid_name(target, "layers::tests::aliases", "-"))
        self.assertFalse(focused.valid_name("tool:architecture", "other::tests::aliases", "-"))

    def test_exact_case(self):
        name = "core::reconstrucao_session::close"
        row = f"R242-01\tlib\t{name}\tkeystore,telemetry\tfixture\n"
        header = "id\ttarget\tname\tfeatures\tnote\n"
        ok = (f"running 1 test\ntest {name} ... ok\n\n"
              "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; "
              "31 filtered out; finished in 0.00s\n").encode()
        with tempfile.TemporaryDirectory() as tmp, patch.object(
            focused.subprocess, "run"
        ) as cargo, patch.object(focused, "sys", create=True) as console:
            path = Path(tmp) / "cases.tsv"
            console.stdout.buffer = io.BytesIO()
            console.stderr.buffer = io.BytesIO()

            for rows, key in [
                (row, "R242-02"), (row + row, "R242-01"),
                (row.replace(name, "old::tests::close"), "R242-01"),
                (row.replace("lib", "test:differential"), "R242-01"),
                (row.replace(name, "--ignored"), "R242-01"),
                (row.replace("keystore", "--all"), "R242-01"),
                (row.replace("lib", "tool:architecture"), "R242-01"),
                ("R242-X\tpython\tsome.test\t-\tx\n", "R242-X"),
            ]:
                with self.subTest(rows=rows, key=key):
                    path.write_text(header + rows)
                    self.assertEqual(focused.run(path, key), 2)
                    cargo.assert_not_called()

            path.write_text(header + row)
            for out, err, status in [
                (b"running 0 tests\n", b"", 0),
                (ok.replace(b"0 ignored", b"1 ignored"), b"", 0),
                (ok.replace(b"close", b"other"), b"", 0),
                (ok + ok, b"", 0), (ok, b"", 101),
                (ok, b"JNI DETECTED ERROR", 0),
                (ok + b"linux: SIGABRT thread=1", b"", 0),
                (ok, b"capability unexpectedly closed", 0),
            ]:
                with self.subTest(out=out, err=err, status=status):
                    cargo.return_value = subprocess.CompletedProcess([], status, out, err)
                    self.assertNotEqual(focused.run(path, "R242-01"), 0)

            for target, options, rust_name, features in [
                ("lib", ["--locked", "--lib"], name, "keystore,telemetry"),
                ("bin:aether", ["--locked", "--bin", "aether"], name, "-"),
                ("test:reconstrucao", ["--locked", "--test", "reconstrucao"], name, "-"),
                ("tool:architecture", ["--manifest-path", "tools/architecture/Cargo.toml",
                                       "--locked", "--bin", "architecture"], "tests::aliases", "-"),
            ]:
                with self.subTest(target=target):
                    cargo.reset_mock()
                    path.write_text(header + f"R242-01\t{target}\t{rust_name}\t{features}\tx\n")
                    stdout = ok.replace(name.encode(), rust_name.encode())
                    cargo.return_value = subprocess.CompletedProcess([], 0, stdout, b"warning\n")
                    self.assertEqual(focused.run(path, "R242-01"), 0)
                    cargo.assert_called_once()
                    flags = ["--features", features] if features != "-" else []
                    self.assertEqual(cargo.call_args.args[0], [
                        "cargo", "test", *options, *flags, "--", rust_name, "--exact", "--nocapture"
                    ])
                    self.assertTrue(console.stdout.buffer.getvalue().endswith(stdout))
                    self.assertTrue(console.stderr.buffer.getvalue().endswith(b"warning\n"))

    def test_resolution_namespace(self):
        # A nested fixture for the resolver may run in the tool, never in the
        # product. Do not admit every test below an arbitrary nested module.
        prefix = "layers::resolution::tests::"
        exact = prefix + "reconstrucao_resolucao::relative_aliases_follow_their_declaring_scope"
        self.assertTrue(focused.valid_name("tool:architecture", exact, "-"))
        for name in [prefix + "legacy", exact.replace("resolution::", "unknown::")]:
            self.assertFalse(focused.valid_name("tool:architecture", name, "-"))
        self.assertFalse(focused.valid_name("tool:architecture", exact, "telemetry"))

    def test_call_scanner_namespaces(self):
        for module in ("calls", "inventory_calls"):
            name = f"{module}::tests::only_the_requested_case"
            self.assertTrue(focused.valid_name("tool:architecture", name, "-"))
            self.assertFalse(focused.valid_name("lib", name, "-"))
            self.assertFalse(focused.valid_name("tool:architecture", f"{module}::other::run", "-"))

    def test_site_catalog(self):
        name = "sites::tests::body_ownership"
        with patch.object(focused.subprocess, "run") as cargo:
            self.assertEqual(focused.select(focused.CASES, "R244-CAT1"), ("tool:architecture", name, "-"))
            self.assertEqual(focused.select(focused.CASES, "R165-HEALTH6")[0], "lib")
            with self.assertRaises(ValueError):
                focused.select(focused.CASES, "R244-CAT7")
            cargo.assert_not_called()
        self.assertFalse(focused.valid_name("lib", name, "-"))
        self.assertFalse(focused.valid_name("tool:architecture", name, "telemetry"))
        for bad in ("sites::body_ownership", "sites::tests::other::test", name + " --all"):
            self.assertFalse(focused.valid_name("tool:architecture", bad, "-"))
