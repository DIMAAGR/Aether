"""Private data only. Model the root and Binder as one historical Rust tree."""
import unittest

from tools.architecture import inventory, test_module_identity


OLD = "src/core/app/activity.rs"
NEW = "src/core/app/activity/mod.rs"
PLAN = ",".join("src/core/app/activity/" + path for path in (
    "mod.rs", "bootstrap.rs", "provision.rs", "session/mod.rs",
    "session/adapter.rs", "session/collection.rs", "session/assets.rs"))
ROW = f"{OLD}\t{PLAN}\tAET-248\tredistribuir\n"
ROOT = "mod binder_domain;\n#[cfg(test)] mod tests { #[test] fn entry() { assert!(true) } }"


class ActivityIdentity(unittest.TestCase):
    def setUp(self):
        tree = self.tree = test_module_identity.ModuleIdentity()
        self.addCleanup(tree.doCleanups)
        tree.setUp()
        old = tree.put(OLD, ROOT)
        docs = tree.table.parent.parent
        for path, line in ((docs / "base.tsv", OLD + "\t" + inventory.digest(old.read_bytes()) + "\n"),
                           (docs / "legado.tsv", OLD + "\tentry\n"), (tree.table, ROW)):
            with path.open("a", encoding="utf-8") as stream:
                stream.write(line)
        tree.manifest = tree.root / "activity.json"
        inventory.freeze(tree.root, tree.manifest)
        self.original = tree.manifest.read_bytes()
        self.assertEqual(tree.check(), [])
        tree.transfer()
        old.rename(tree.root / NEW)

    def reject(self, file, edits):
        path = self.tree.root / file
        data = path.read_text()
        for before, after in edits:
            with self.subTest(file=file, changed=after):
                self.assertIn(before, data)
                self.tree.put(file, data.replace(before, after, 1))
                self.assertIn(OLD, self.tree.check())
                self.tree.put(file, data)

    def test_route(self):
        self.assertEqual(self.tree.check(), [])
        self.tree.put(NEW, ROOT + "\nfn helper() {}")
        self.assertEqual(self.tree.check(), [])
        self.assertEqual(self.tree.manifest.read_bytes(), self.original)

    def test_authority(self):
        self.reject("src/core/app/mod.rs", [('feature="keystore"', "test"),
                                           ("pub mod", "mod"), ("pub mod", '#[path="other.rs"] pub mod')])
        self.reject(NEW, [("mod binder_domain;", replacement) for replacement in (
            "pub mod binder_domain;", "/* mod binder_domain; */", "wrap! { mod binder_domain; }",
            '#[cfg_attr(test,path="other.rs")] mod binder_domain;', "mod binder_domain; mod binder_domain;")])
        self.reject(NEW, [("true", "false"), ("entry()", "renamed()"), ("mod tests", "mod renamed")])

    def test_boundaries(self):
        self.reject(self.tree.table, [(ROW, replacement) for replacement in (
            "", ROW * 2, ROW.replace("248", "249"), ROW.replace("redistribuir", "mover"),
            ROW.replace(",src/core/app/activity/session/assets.rs", ""),
            ROW.replace(NEW, NEW + "," + NEW), ROW + ROW.replace(OLD, OLD.upper()).replace(PLAN, "other.rs"),
            ROW + "extra.rs\tsrc/core/app/activity/tmp/../MOD.rs\tX\tY\n")])
        alt = self.tree.put(OLD, ROOT)
        self.assertIn(OLD, self.tree.check())
        alt.unlink()
        alt.symlink_to("absent")
        self.assertIn(OLD, self.tree.check())
        alt.unlink()
        facade = self.tree.root / NEW
        facade.unlink()
        self.assertIn(OLD, self.tree.check())
        facade.symlink_to(self.tree.put("other.rs", ROOT))
        self.assertIn(OLD, self.tree.check())
