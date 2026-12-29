"""Inert module layouts for the legacy inventory. Never build the fixture."""
import tempfile
import unittest
from pathlib import Path

from tools.architecture import inventory


ACT = "src/core/app/activity/"
DOMAIN = ACT + "binder_domain/"
MOVES = {
    "binder_domain": "mod.rs,participants.rs,broker.rs",
    "artd": "artd.rs",
    "binder_grants": "grants.rs",
    "binder_services": "services.rs",
    "child_sample": "child_sample.rs",
    "installer": "installer.rs",
    "managed": "managed.rs",
    "direct_domain": "direct/mod.rs,direct/participants.rs",
}
PARENT = '''mod artd;
pub(super) mod child_sample;
pub(super) mod direct;
mod installer;
mod managed;
mod grants;
mod services;
mod participants;
mod broker;
#[path="../broker_layout.rs"] mod layout;
#[path="../session_broker.rs"] mod session;
'''
DIRECT = '''#[path="angle.rs"] mod angle;
#[path="presenter.rs"] pub(in super::super) mod presenter;
'''


class ModuleIdentity(unittest.TestCase):
    def put(self, name, text):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
        return path

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.manifest = self.root / "saved.json"
        self.put("src/lib.rs", "mod core;")
        self.put("src/core/mod.rs", "pub(crate) mod app;")
        self.put("src/core/app/mod.rs", '#[cfg(feature="keystore")] pub mod activity;')
        self.put("src/core/app/activity.rs", "mod binder_domain;")
        self.put(ACT + "session_broker.rs", '#[path="broker_trace.rs"] mod trace;')
        for name in ("broker_trace", "broker_layout", "angle", "presenter"):
            self.put(ACT + name + ".rs", "")
        base, legacy = "caminho\tsha256\n", "origem\tnome\n"
        moves = "origem\tdestinos\ttarefa\tdecisão\n"
        self.suites = {}
        for i, (stem, targets) in enumerate(MOVES.items()):
            old = ACT + stem + ".rs"
            suite = ""
            if stem != "child_sample":
                attrs = "#[ignore] " if stem == "artd" else ""
                suite = ("#[cfg(test)] mod tests { " + attrs +
                         "#[test] fn same() { let _ = " + str(i) + "; } }")
                legacy += old + "\tsame\n"
            self.suites[stem] = suite
            body = DIRECT if stem == "direct_domain" else ""
            if stem == "binder_domain":
                body = (PARENT.replace("mod participants;\nmod broker;\n", "")
                        .replace("../", "").replace("pub(super) mod direct;",
                            '#[path="direct_domain.rs"] pub(super) mod direct;'))
                for module in ("grants", "services"):
                    body = body.replace("mod " + module + ";", f'#[path="binder_{module}.rs"] mod {module};')
            data = self.put(old, body + suite).read_bytes()
            base += old + "\t" + inventory.digest(data) + "\n"
            dest = ",".join(DOMAIN + name for name in targets.split(","))
            moves += old + "\t" + dest + "\tAET-248\tredistribuir\n"
        self.put("src/old.rs", self.suites["installer"])
        base += "src/old.rs\t" + inventory.digest(self.suites["installer"].encode()) + "\n"
        legacy += "src/old.rs\tsame\n"
        moves += "src/old.rs\tsrc/old/mod.rs\tother\tother\n"
        docs = "docs/research/reconstrucao/"
        self.put(docs + "base.tsv", base)
        self.put(docs + "legado.tsv", legacy)
        self.table = self.put(docs + "indices/migracao.tsv", moves)
        inventory.freeze(self.root, self.manifest)
        self.assertEqual(self.check(), [])

    def check(self):
        return inventory.check(self.root, self.manifest)

    def transfer(self, partial=False):
        for stem, targets in MOVES.items():
            path = self.root / (ACT + stem + ".rs")
            if partial and stem == "direct_domain":
                continue
            path.unlink(missing_ok=True)
            body = ""
            if stem == "binder_domain":
                body = ('#[path="../direct_domain.rs"] ' if partial else "")
                body = PARENT.replace("pub(super) mod direct;", body + "pub(super) mod direct;")
            if stem == "direct_domain":
                body = DIRECT.replace('path="', 'path="../../') + "mod participants;\n"
            first, *others = targets.split(",")
            self.put(DOMAIN + first, body + self.suites[stem])
            for other in others:
                self.put(DOMAIN + other, "")
        self.assertEqual(self.check(), [])

    def reject(self, name, changes):
        path = self.root / name
        old = path.read_text()
        for before, after in changes:
            with self.subTest(name=name, after=after):
                self.assertIn(before, old)
                self.put(name, old.replace(before, after, 1))
                self.assertTrue(self.check())
                self.put(name, old)

    def test_routes(self):
        saved = self.manifest.read_bytes()
        self.transfer(partial=True)
        self.reject(DOMAIN + "mod.rs", [("../direct_domain.rs", "direct_domain.rs")])
        self.transfer()
        self.put("src/old/mod.rs", (self.root / "src/old.rs").read_text())
        (self.root / "src/old.rs").unlink()
        artd = DOMAIN + "artd.rs"
        self.put(artd, self.suites["artd"] + "\n#[cfg(test)] mod new { #[test] fn added() {} }")
        self.assertEqual(self.check(), [])
        self.reject(artd, [("#[ignore]", ""), ("let _ = 1", "let _ = 2"),
                           ("same()", "renamed()"), ("mod tests", "mod alias"),
                           (self.suites["artd"], self.suites["artd"].replace(
                               "#[ignore]", "hidden! { #[ignore]") + "}"),
                           (self.suites["artd"], self.suites["installer"])])
        self.assertEqual(self.manifest.read_bytes(), saved)

    def test_declarations(self):
        self.transfer()
        self.reject("src/lib.rs", [("mod core;", "/* mod core; */"),
                                   ("mod core;", "mod x { mod core; }")])
        self.reject("src/core/app/mod.rs", [('feature="keystore"', "test"),
                                            ("#[cfg", "#[cfg(any())] #[cfg")])
        self.reject("src/core/app/activity.rs", [("mod binder_domain;", "mod binder_domain {}")])
        self.reject(DOMAIN + "mod.rs", [
            ("mod artd;", alt) for alt in ("", "mod renamed;", "mod artd; mod artd;",
                "pub mod artd;", "#[cfg(any())] mod artd;", 'include!("other.rs"); mod artd;',
                '#[cfg_attr(test, path="other.rs")] mod artd;',
                'mod artd; #[path="artd.rs"] mod extra;', "wrap! { mod artd; }")])
        self.reject(DOMAIN + "direct/mod.rs", [("../../angle.rs", "../angle.rs")])
        self.reject(DOMAIN + "artd.rs", [("#[cfg(test)]", "#![cfg(any())]\n#[cfg(test)]")])

    def test_boundaries(self):
        self.transfer()
        for extra in ("src/core.rs", "src/core/app/activity/mod.rs", ACT + "artd.rs",
                      DOMAIN + "artd/mod.rs", DOMAIN + "direct.rs"):
            with self.subTest(extra=extra):
                path = self.put(extra, self.suites["artd"])
                self.assertTrue(self.check())
                path.unlink()
        self.reject(self.table, [("AET-248", "AET-250"), ("redistribuir", "mover"),
                                 ("artd.rs\t", "alias.rs\t"), (DOMAIN + "artd.rs", "other.rs")])
        line = self.table.read_text().splitlines(keepends=True)[2]
        self.reject(self.table, [(line, line + line), (line, line + "extra.rs\t" + DOMAIN + "artd.rs\tX\tY\n")])
        path = self.root / (DOMAIN + "artd.rs")
        path.unlink()
        self.assertTrue(self.check())
        path.symlink_to(self.put("outside.rs", self.suites["artd"]))
        self.assertTrue(self.check())

    def test_aliases(self):
        self.transfer()
        line = self.table.read_text().splitlines(keepends=True)[2]
        for target in ("./artd.rs", "nested/../artd.rs", "ARTD.rs"):
            foreign = "extra.rs\t" + DOMAIN + target + "\tX\tY\n"
            self.reject(self.table, [(line, line + foreign)])
        self.reject("src/lib.rs", [("mod core;", "mod core; mod r#core;")])
        self.reject(DOMAIN + "mod.rs", [("mod artd;", "mod artd; mod r#artd;")])
