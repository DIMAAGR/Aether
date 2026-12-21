"""Own ARM64 ELF controls for the static single-owner oracle; no execution."""
import contextlib
import io
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import single_owner

NDK = "28.2.13676358"
SDK = Path(os.environ.get("ANDROID_HOME", Path.home() / "Library/Android/sdk"))
BIN = Path(os.environ.get("ANDROID_NDK_HOME", SDK / "ndk" / NDK)) / "toolchains/llvm/prebuilt/darwin-x86_64/bin"


@unittest.skipUnless((BIN / "clang").is_file() and (BIN / "llvm-nm").is_file(), "pinned NDK absent")
class SingleOwnerTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name).resolve()
        self.system = self.root / "system"
        self.system.mkdir()
        self.integrations = self.root / "integrations"
        self.integrations.mkdir()
        original = self.system / "liboriginal.so"
        self.build(original, "int original_api(void) { return 1; }",
                   "VER_1 { global: original_api; local: *; };")

    def build(self, output, contents, version=None):
        source = output.with_suffix(".c")
        source.write_text(contents)
        flags = []
        if version is not None:
            version_file = output.with_suffix(".map")
            version_file.write_text(version)
            flags.append(f"-Wl,--version-script={version_file}")
        subprocess.run([BIN / "clang", "--target=aarch64-linux-android35", "-fPIC", "-shared",
                        "-nostdlib", "-Wl,-z,max-page-size=16384", *flags, source, "-o", output], check=True)
        return str(output.relative_to(self.root))

    def audit(self, roles, *flags):
        argv = ["--nm", str(BIN / "llvm-nm"), "--root", str(self.root), "--system", str(self.system),
                "--resolve", str(self.integrations), *flags]
        output = io.StringIO()
        with patch.object(single_owner, "ROLES", roles), patch.object(single_owner, "CONSUMERS", {name: [] for name in roles}), contextlib.redirect_stdout(output):
            result = single_owner.main(argv)
        return result, [json.loads(line) for line in output.getvalue().splitlines()]

    def test_import_cannot_use_library_of_another_role(self):
        provider = self.build(self.integrations / "provider.so", "int own_api(void) { return 1; }")
        consumer = self.build(self.integrations / "consumer.so",
                              "extern int own_api(void); int own_call(void) { return own_api(); }")
        status, rows = self.audit({"first": [consumer, provider]})
        self.assertEqual(status, 0, rows)
        status, rows = self.audit({"first": [consumer], "second": [provider]})
        self.assertEqual(status, 1)
        self.assertTrue(any(row.get("role") == "first" and row.get("sample") == ["own_api"] for row in rows))

    def test_unlisted_integration_and_missing_reference_do_not_pass(self):
        self.build(self.integrations / "libaether_orphan.so", "int orphan_api(void) { return 1; }")
        consumer = self.build(self.integrations / "consumer.so",
                              "extern int orphan_api(void); int own_call(void) { return orphan_api(); }")
        status, rows = self.audit({"first": [consumer]})
        self.assertEqual(status, 1)
        self.assertTrue(any(row.get("sample") == ["orphan_api"] for row in rows))
        empty = self.root / "empty"
        empty.mkdir()
        for directory in (empty, self.root / "missing"):
            with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as raised:
                self.audit({"first": [consumer]}, "--system", str(directory), "--baseline")
            self.assertEqual(raised.exception.code, 2)

    def test_own_strong_and_versioned_original_overlap(self):
        first = self.build(self.integrations / "first.so",
                           "int JNI_OnLoad(void) { return 1; } int own_api(void) { return 2; }")
        neutral = self.build(self.integrations / "neutral.so", "int JNI_OnLoad(void) { return 3; }")
        self.assertEqual(self.audit({"first": [first, neutral]})[0], 0)
        duplicate = self.build(self.integrations / "duplicate.so",
                               "int own_api(void) { return 4; } int original_api(void) { return 5; }")
        status, rows = self.audit({"first": [first, duplicate]})
        self.assertEqual(status, 1)
        owners = next(row["owners"] for row in rows if row.get("library") == duplicate and "owners" in row)
        self.assertEqual(owners["liboriginal.so"]["sample"], ["original_api"])
        self.assertEqual(owners["role:" + first]["sample"], ["own_api"])
        self.assertEqual(self.audit({"first": [first, duplicate]}, "--baseline")[0], 0)
        status, rows = self.audit({"first": [first], "second": [duplicate]})
        self.assertEqual(status, 1)
        self.assertFalse(any("role:" + first in row.get("owners", {}) for row in rows))

    def test_invalid_original_does_not_pass_baseline(self):
        (self.system / "invalid.so").write_bytes(b"not ELF")
        errors = io.StringIO()
        with contextlib.redirect_stderr(errors), self.assertRaises(subprocess.CalledProcessError):
            self.audit({"first": []}, "--baseline")
        self.assertIn("invalid.so", errors.getvalue())


if __name__ == "__main__":
    unittest.main()
