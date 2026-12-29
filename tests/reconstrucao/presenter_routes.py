"""AET-250. Separate route admission from verification of the real test text."""
from collections import Counter
from hashlib import sha256
from pathlib import Path
import unittest

from tools.architecture import inventory, test_module_identity as layouts

from .binder_migration import expected_cases, PREFIX, ROOT

ACT = layouts.ACT
DIRECT = layouts.DOMAIN + "direct/"
ANGLE = DIRECT + "angle.rs"
VIEW = DIRECT + "presenter/"
PRESENTER = VIEW + "mod.rs"
CHILDREN = ("command", "orders", "window")
FREE = "launcher_requests_are_whole_and_known"
ROOT_TEST = "#[test] fn " + FREE + "() {}"
HEADERS = "mod angle;\npub(in super::super) mod presenter;\n"
FILES = (ANGLE, PRESENTER, *(VIEW + name + ".rs" for name in CHILDREN))
ORIGINALS = (ACT + "angle.rs", ACT + "presenter.rs")


class PresenterRoutes(unittest.TestCase):
    def layout(self):
        # Use the inert Binder scaffold only. Never run another test selector.
        f = layouts.ModuleIdentity()
        f.setUp()
        self.addCleanup(f.doCleanups)
        docs = f.root / "docs/research/reconstrucao"
        base, legacy = docs / "base.tsv", docs / "legado.tsv"
        with base.open("a") as files, legacy.open("a") as names, f.table.open("a") as plan:
            for old, targets in zip(ORIGINALS, ((ANGLE,), FILES[1:])):
                module = Path(old).stem
                suite = "#[cfg(test)] mod tests { #[test] fn " + module + "_case() {} }"
                if module == "presenter":
                    suite = ROOT_TEST + "\n" + suite
                    names.write(f"{old}\t{FREE}\n")
                files.write(old + "\t" + inventory.digest(f.put(old, suite).read_bytes()) + "\n")
                names.write(f"{old}\t{module}_case\n")
                plan.write(old + "\t" + ",".join(targets) + "\tAET-250\tredistribuir\n")
        f.manifest = f.root / "owners.json"
        inventory.freeze(f.root, f.manifest)
        self.assertEqual(f.check(), [])
        return f

    def move(self, f):
        f.transfer()
        direct = DIRECT + "mod.rs"
        before = layouts.DIRECT.replace('path="', 'path="../../')
        text = (f.root / direct).read_text()
        self.assertEqual(text.count(before), 1)
        f.put(direct, text.replace(before, HEADERS))
        for old, target in zip(ORIGINALS, FILES):
            path = f.root / old
            body = path.read_text()
            if target == PRESENTER:
                body = "".join("mod " + child + ";\n" for child in CHILDREN) + body
            f.put(target, body)
            path.unlink()
        for child in FILES[2:]:
            f.put(child, "")
        self.assertEqual(f.check(), [])

    def test_transfer(self):
        f = self.layout()
        original = f.manifest.read_bytes()
        f.transfer(partial=True)
        self.move(f)
        for name in (ANGLE, PRESENTER):
            f.reject(name, [("_case() {}", "_case() { changed(); }"),
                            ("mod tests", "mod replacement")])
        self.assertEqual(f.manifest.read_bytes(), original)

    def test_boundaries(self):
        f = self.layout()
        for target in FILES:
            early = f.put(target, "")
            self.assertTrue(f.check(), target)
            early.unlink()
        f.transfer(partial=True)
        early = f.put(ANGLE, "")
        self.assertTrue(f.check())
        early.unlink()
        self.move(f)
        for name in (*ORIGINALS, DIRECT + "presenter.rs", DIRECT + "angle/mod.rs",
                     VIEW + "window/mod.rs"):
            with self.subTest(name=name):
                alternate = f.put(name, "")
                self.assertTrue(f.check())
                alternate.unlink()
        for name in FILES:
            with self.subTest(name=name):
                path = f.root / name
                original = path.read_text()
                path.unlink()
                self.assertTrue(f.check())
                path.symlink_to(f.root / "absent.rs")
                self.assertTrue(f.check())
                path.unlink()
                path.symlink_to(f.put("foreign.rs", original))
                self.assertTrue(f.check())
                path.unlink()
                f.put(name, original)
        line = f.table.read_text().splitlines(keepends=True)[-1]
        f.reject(f.table, [
            (line, ""), (line, line + line), ("AET-250", "AET-248"),
            (line, line.replace("redistribuir", "preservar")),
            (line, line.replace("orders.rs", "order.rs")),
            (line, line + "alien.rs\t" + VIEW + "sub/../ORDERS.rs\tX\tY\n"),
        ])
        self.assertEqual(f.check(), [])

    def test_declarations(self):
        f = self.layout()
        self.move(f)
        f.reject(DIRECT + "mod.rs", [
            ("mod angle;", text) for text in (
                "", "pub mod angle;", "#[cfg(any())] mod angle;", "mod angle; mod angle;",
                '#[path="../../angle.rs"] mod angle;', 'include!("angle.rs"); mod angle;',
                "/* mod angle; */", "wrapper!{mod angle;}",
            )] + [("pub(in super::super) mod presenter;", "pub(super) mod presenter;")])
        f.reject(PRESENTER, [
            ("mod window;", "mod other;"), ("mod command;", "mod command {}"),
            ("mod orders;", "#[cfg(test)] mod orders;"),
            (ROOT_TEST, "mod inner { " + ROOT_TEST + " }"),
            (ROOT_TEST, "#[cfg(any())] " + ROOT_TEST),
            (ROOT_TEST, ROOT_TEST + ROOT_TEST), (FREE, "different"),
            (ROOT_TEST, "#[ignore] " + ROOT_TEST), (ROOT_TEST, ""),
        ])
        f.reject(ANGLE, [("#[cfg(test)]", ROOT_TEST + "\n#[cfg(test)]")])
        f.put(VIEW + "window.rs", 'include!("outside.rs");')
        self.assertTrue(f.check())

    def test_census(self):
        # Whole-region hashes include helper functions not covered by blocks().
        for name in ORIGINALS:
            self.assertFalse(inventory.present(ROOT / name), name)
        for name in FILES:
            inventory.unique_module(ROOT, name)
            inventory.source(ROOT, name)
        expected = Counter(name for name in expected_cases()
                           if name.startswith((PREFIX + "direct::angle::", PREFIX + "direct::presenter::")))
        self.assertEqual(sum(expected.values()), 10)
        actual = Counter()
        for path, module in ((ANGLE, "angle"), (PRESENTER, "presenter")):
            for name, _ in inventory.blocks(ROOT / path):
                scope = "" if name == FREE else "tests::"
                actual[PREFIX + "direct::" + module + "::" + scope + name] += 1
        self.assertEqual(actual, expected)
        for name, marker, size, digest in [
            (ANGLE, b"#[cfg(test)]\nmod tests {", 1700,
             "1f79959741678271ae002dca663eee045864cc922e600a15023ca08f70c4100f"),
            (PRESENTER, b"#[cfg(test)]\nmod tests {", 10105,
             "f95d88117bb873d5314ac0168d504e203af53219048a15c8828f82ae30a8acd1"),
            (PRESENTER, b"#[test]\nfn launcher_requests_are_whole_and_known", 820,
             "a5e1c260693f5dfa33eb652aa8b66cd745f0437fbae0ba44217353ba8773c374"),
        ]:
            data = (ROOT / name).read_bytes()
            self.assertEqual(data.count(marker), 1)
            start = data.index(marker)
            self.assertEqual(sha256(data[start:start + size]).hexdigest(), digest)
        for child, symbol in zip(CHILDREN, ("command", "relay", "observe")):
            self.assertIn("fn " + symbol + "(", (ROOT / VIEW / (child + ".rs")).read_text())
        plan = inventory.rows(ROOT / "docs/research/reconstrucao/indices/migracao.tsv")
        targets = inventory.binder_targets(ROOT, plan)
        for old, target in zip(ORIGINALS, FILES):
            self.assertEqual(targets[old], target)
