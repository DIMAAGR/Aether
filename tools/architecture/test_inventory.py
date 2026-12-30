"""Synthetic repository only. No legacy fixture is executed by these controls."""
import hashlib
import json
import tempfile
import unittest
from pathlib import Path

from tools.architecture import inventory


class InventoryTests(unittest.TestCase):
    def test_signing_transfer_requires_exact_case_and_live_module(self):
        source = Path("src/subsystems/android/package/settings/signing")
        original = source / "file.rs"
        target = self.root / original
        target.parent.mkdir(parents=True)
        (target.parent / "mod.rs").write_bytes((source / "mod.rs").read_bytes())
        target.write_bytes(original.read_bytes())
        self.assertTrue(inventory.signing_transfer(self.root))
        target.write_text(target.read_text().replace("1024", "2048"))
        self.assertFalse(inventory.signing_transfer(self.root))
        target.write_bytes(original.read_bytes())
        (target.parent / "mod.rs").write_text("// mod file;\n")
        self.assertFalse(inventory.signing_transfer(self.root))
        target.unlink()
        self.assertFalse(inventory.signing_transfer(self.root))

    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.output = self.root / "frozen.json"
        self.docs = self.root / "docs/research/reconstrucao"
        self.docs.mkdir(parents=True)
        self.files = {
            "tests/differential/run.sh": b"exit 41\n",
            "tests/fixtures/a.bin": b"\x00\xff",
            "interfaces/settings/tests/gui.py": b"raise SystemExit\n",
            "tasks/evidencias/001/case.script": b"probe",
            "tools/release/verify_install.sh": b"exit 42",
            ".github/roadmap/test_sync.py": b"def test_x(): pass",
            "src/main.rs": b"fn main() {}",
        }
        self.legacy = ".github/roadmap/test_sync.py\t1\ttest_x\n"

    def prepare(self):
        rows = ["caminho\tsha256\n"]
        for name, data in self.files.items():
            path = self.root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
            rows.append(f"{name}\t{hashlib.sha256(data).hexdigest()}\n")
        (self.docs / "base.tsv").write_text("".join(rows))
        (self.docs / "legado.tsv").write_text("origem\tlinha\tnome\n" + self.legacy)

    def test_freeze(self):
        self.prepare()
        script = self.root / "tests/differential/run.sh"
        script.write_bytes(b"exit 0")
        with self.assertRaises(ValueError):
            inventory.freeze(self.root, self.output)
        self.assertFalse(self.output.exists())
        script.write_bytes(self.files["tests/differential/run.sh"])
        inventory.freeze(self.root, self.output)
        saved = json.loads(self.output.read_bytes())
        self.assertEqual(set(saved["files"]), self.files.keys() - {"src/main.rs"})
        with self.assertRaises(FileExistsError):
            inventory.freeze(self.root, self.output)

    def test_check(self):
        self.prepare()
        inventory.freeze(self.root, self.output)
        (self.root / "tests/new.rs").touch()
        self.assertEqual(inventory.check(self.root, self.output), [])
        (self.root / "tests/differential/run.sh").chmod(0o755)
        (self.root / "tests/fixtures/a.bin").unlink()
        (self.root / "interfaces/settings/tests/gui.py").write_text("pass")
        original = self.root / "tools/release/verify_install.sh"
        moved = original.rename(self.root / "replacement")
        original.symlink_to(moved)
        self.assertEqual(set(inventory.check(self.root, self.output)), {
            "tests/differential/run.sh", "tests/fixtures/a.bin",
            "interfaces/settings/tests/gui.py", "tools/release/verify_install.sh",
        })
        saved = json.loads(self.output.read_bytes())
        del saved["files"]["tests/fixtures/a.bin"]
        self.output.write_text(json.dumps(saved))
        with self.assertRaises(ValueError):
            inventory.check(self.root, self.output)

    def test_inline(self):
        rust = "src/main.rs"
        source = b'''fn main() {}
#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "manual"]
    fn old() {
        let _ = r##"}"##; /* } /* { */ } */
        assert_eq!('}', '}'); // }
        assert!(true);
    }
}
'''
        self.files[rust] = source
        self.legacy += "src/main.rs\t6\told\n"
        self.prepare()
        inventory.freeze(self.root, self.output)
        changed = source.replace(b"main", b"real").replace(
            b"    #[test]", b"    #[test] fn new() {}\n    #[test]")
        path = self.root / rust
        path.write_bytes(changed)
        self.assertEqual(inventory.check(self.root, self.output), [])
        for before, after in [(b"true", b"false"), (b"old", b"renamed"),
                              (b"ignore", b"allow"), (b"mod tests", b"mod hidden"),
                              (b"cfg(test)", b"cfg(any())"), (b"#[test]", b"")]:
            with self.subTest(before=before):
                path.write_bytes(changed.replace(before, after))
                self.assertEqual(inventory.check(self.root, self.output), [rust])

    def test_migration(self):
        self.files["src/main.rs"] = b"""#[cfg(test)]
fn helper() {}
#[gpui::test]
async fn old() { assert!(true); }
"""
        self.legacy += "src/main.rs\t4\told\n"
        self.prepare()
        (self.docs / "indices").mkdir()
        (self.docs / "indices/migracao.tsv").write_text(
            "origem\tdestinos\nsrc/main.rs\tsrc/main/mod.rs,src/main/part.rs\n")
        inventory.freeze(self.root, self.output)
        original = self.root / "src/main.rs"
        target = self.root / "src/main/mod.rs"
        target.parent.mkdir()
        original.rename(target)
        self.assertEqual(inventory.check(self.root, self.output), [])
        target.rename(self.root / "src/main/part.rs")
        self.assertEqual(inventory.check(self.root, self.output), ["src/main.rs"])

    def test_cli(self):
        self.prepare()
        args = [str(self.output)]
        self.assertEqual(inventory.main(["freeze", *args], self.root), 0)
        self.assertEqual(inventory.main(["check", *args], self.root), 0)
        self.assertEqual(inventory.main(["freeze", *args], self.root), 2)
        (self.root / "tests/fixtures/a.bin").unlink()
        self.assertEqual(inventory.main(["check", *args], self.root), 1)
        self.output.write_text("{}")
        self.assertEqual(inventory.main(["check", *args], self.root), 2)

    def test_missing_oracle(self):
        self.files["src/main.rs"] = b"#[test]\nfn old() { assert!(true); }\n"
        self.legacy += "src/main.rs\t2\told\n"
        self.prepare()
        inventory.freeze(self.root, self.output)
        saved = json.loads(self.output.read_bytes())
        saved["inline"]["src/main.rs"].clear()
        self.output.write_text(json.dumps(saved))
        (self.root / "src/main.rs").write_text("fn main() {}")
        with self.assertRaises(ValueError):
            inventory.check(self.root, self.output)
