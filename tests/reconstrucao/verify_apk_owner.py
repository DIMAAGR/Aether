"""Keep the Android signature helper and the static inventory on identical bytes."""
import ast
import hashlib
import json
from pathlib import Path
import tempfile
import unittest

from .selecao import ROOT


OWNER = Path("src/subsystems/android/package/signature/VerifyApk.java")
OLD = Path("src/interfaces/cli/inspect/VerifyApk.java")
JAVA_SHA256 = "fb7ef8cd54f707e4ab60c35608e754a9e9ebe2665dc83c9232d2fbb6b98fd3c7"


def inventory(root):
    """Run the actual receipt functions without starting the campaign or loading tools."""
    script = root / "tests/differential/compat_campaign.py"
    env = dict(Path=Path, ROOT=root, TOOLS=root / "tools", __file__=str(script),
               hashlib=hashlib, json=json)
    for file, names in [(script.with_name("compat_sources.py"), {"digest"}),
                        (script, {"checkpoint", "prior_record"})]:
        tree = ast.parse(file.read_text())
        tree.body = [node for node in tree.body
                     if isinstance(node, ast.FunctionDef) and node.name in names]
        if {node.name for node in tree.body} != names:
            raise AssertionError(file.name)
        exec(compile(tree, str(file), "exec"), env)
    return env


class VerifyApkOwner(unittest.TestCase):
    def test_single_android_source(self):
        self.assertEqual(list((ROOT / "src").rglob("VerifyApk.java")), [ROOT / OWNER])
        self.assertFalse((ROOT / OLD).exists())
        source = (ROOT / OWNER).read_bytes()
        self.assertEqual(len(source), 3338)
        self.assertEqual(hashlib.sha256(source).hexdigest(), JAVA_SHA256)
        rust = (ROOT / OWNER.with_name("verifier.rs")).read_text()
        for literal in ['include_bytes!("VerifyApk.java")', 'b"VerifyApk.java",',
                        '\n        "VerifyApk.java",']:
            self.assertEqual(rust.count(literal), 1)

    def test_inventory_rejects_changed_inputs(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            inputs = [Path("tests/differential/compat_campaign.py"),
                      Path("tests/differential/compat_sources.py")]
            for path in inputs:
                (root / path).parent.mkdir(parents=True, exist_ok=True)
                (root / path).write_bytes((ROOT / path).read_bytes())
            # The staged tree always has the new layout, even before the move.
            (java,) = (ROOT / "src").rglob("VerifyApk.java")
            (root / OWNER).parent.mkdir(parents=True)
            (root / OWNER).write_bytes(java.read_bytes())
            for name in ["tools/aapt2", "tools/apksigner", "tools/lib/apksigner.jar",
                         "target/release/aether", "sample.apk"]:
                (root / name).parent.mkdir(parents=True, exist_ok=True)
                (root / name).write_bytes(name.encode())
            api = inventory(root)
            tools = api["checkpoint"]()
            self.assertEqual(tools["VerifyApk.java"], JAVA_SHA256)
            apk = root / "sample.apk"
            case = root / "example"
            case.mkdir()
            row = dict(name=case.name, tools=tools, sha256=api["digest"](apk),
                       admission="blocked AET-062", inspected=True)
            meta = case / "fixture.json"
            meta.write_text(json.dumps(row))

            def previous():
                return api["prior_record"](root, case.name, api["checkpoint"](), apk, row)

            self.assertEqual(previous(), row)
            for path in [OWNER, *inputs, Path("tools/lib/apksigner.jar"), Path("sample.apk")]:
                with self.subTest(path=path):
                    file = root / path
                    before = file.read_bytes()
                    file.write_bytes(before + b"\n")
                    self.assertIsNone(previous())
                    file.write_bytes(before)
                    self.assertEqual(previous(), row)
            meta.write_text(json.dumps(dict(row, inspected=False)))
            self.assertIsNone(previous())
