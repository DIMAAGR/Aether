"""AET-253. Synthetic snapshots only, no consumer is compiled or executed."""
from hashlib import sha256
import json
import unittest

from tools.architecture import consumers

A = "tests/fixtures/a.txt"
B = "tests/fixtures/b.txt"
SRC = "src/lib.rs"
CODE = b'''fn open() {
    let _ = include_str!("../tests/fixtures/a.txt");
    let _ = include_str!("../tests/fixtures/b.txt");
}
'''


def image(code=CODE):
    both = b"same payload"
    mark = [sha256(both).hexdigest(), False]
    frozen = {"files": {A: mark, B: mark, SRC: mark}, "inline": {SRC: []}}
    return {SRC: code, A: both, B: both, "Cargo.toml": b"",
            consumers.FROZEN: json.dumps(frozen).encode()}


class ConsumerLinks(unittest.TestCase):
    def accepted(self, files):
        ledger = consumers.snapshot(files)
        files[consumers.LEDGER] = ledger
        self.assertEqual(consumers.check(files), [])
        return ledger

    def test_swap(self):
        files = image()
        ledger = self.accepted(files)
        self.assertEqual(len(ledger.splitlines()), 3)
        self.assertIn(sha256(files[A]).hexdigest().encode(), ledger)
        for modified in (CODE.replace(b"a.txt", b"x").replace(b"b.txt", b"a.txt").replace(
                b"/x", b"/b.txt"), CODE.replace(b"a.txt", b"b.txt")):
            files[SRC] = modified
            self.assertTrue(consumers.check(files))

    def test_identity(self):
        path = b'#[path="../tests/fixtures/a.txt"] pub(crate) mod wire;\n'
        files = image(path + CODE)
        self.accepted(files)
        files[SRC] = path + b"\nfn unrelated() {}\n" + CODE.replace(b"let _", b"\n let _")
        self.assertEqual(consumers.check(files), [])
        for changed in (path.replace(b"wire", b"other") + CODE, path + CODE.replace(b"open", b"read"),
                        path + CODE.replace(b"include_str!", b"include_bytes!"),
                        path + b"#[cfg(test)]\n" + CODE, path + CODE + CODE,
                        path, CODE, b""):
            files[SRC] = changed
            self.assertTrue(consumers.check(files))

    def test_staged(self):
        files = image()
        ledger = self.accepted(files)
        lines = ledger.splitlines(keepends=True)
        for edited in (lines[:-1], lines + lines[1:], lines[:1]):
            files[consumers.LEDGER] = b"".join(edited)
            self.assertTrue(consumers.check(files))
        files[consumers.LEDGER] = ledger
        files[A] = b"same payloae"
        self.assertTrue(consumers.check(files))
        # Restamping an edge with today's bytes cannot authorize drift from legacy.json.
        files[consumers.LEDGER] = consumers.snapshot(files)
        self.assertTrue(consumers.check(files))
        del files[A]
        self.assertTrue(consumers.check(files))

    def test_refusal(self):
        files = image(b'''
/* fixture /* include!("wrong") */ outside */
const TEXT:&str=r##"include_str!("wrong")"##;
// #[path = "ignored"]
#[cfg(test)]
mod examples {
    fn run(){let _=include_str!(concat!(env!("CARGO_MANIFEST_DIR"),
                                      "/tests/fixtures/a.txt",));}
}
''')
        ledger = self.accepted(files)
        self.assertEqual(len(ledger.splitlines()), 2)
        self.assertIn(A.encode(), ledger)
        self.assertIn(b"cfg(test)", ledger)
        for path in (b"/tests/fixtures/a.txt", b"../../tests/fixtures/a.txt", b"../tests/fixtures/a\0"):
            with self.assertRaises(ValueError):
                consumers.snapshot(image(b'const IN:&str=include_str!("'+path+b'");'))
        with self.assertRaises(ValueError):
            consumers.snapshot(image(b'fn x(){include_bytes!(unknown!());}'))

    def test_exceptions(self):
        code = b'''
#[path="../src"] mod own {mod another;}
const BUILD:&[u8]=include_bytes!(concat!(env!("OUT_DIR"), "/x"));
const CHECK:&[u8]=include_bytes!("lib.rs");
const DOC:&str=include_str!("mutable.txt");
'''
        files = image(code)
        files["src/mutable.txt"] = b"current"
        ledger = self.accepted(files)
        for label in (b"OUT_DIR", b"directory", b"inline", b"mutable"):
            self.assertIn(label, ledger)
        files["src/mutable.txt"] = b"new"
        self.assertEqual(consumers.check(files), [])
        files[SRC] += CODE
        self.assertTrue(consumers.check(files))

    def test_context(self):
        code = b'''impl Alpha {
            #[cfg(test)]
            fn frame() -> [u8; 4] {
                let _ = include_str!("../tests/fixtures/a.txt");
                [0; 4]
            }
            fn tag() -> &'static str { include_str!("../tests/fixtures/b.txt") }
        }'''
        files = image(code)
        ledger = self.accepted(files)
        self.assertIn(b"Alpha::frame\t1\tinclude_str\tcfg(test)", ledger)
        self.assertIn(b"Alpha::tag\t1\tinclude_str\tsource", ledger)
        files[SRC] = code.replace(b"Alpha", b"Beta")
        self.assertTrue(consumers.check(files))

    def test_templates(self):
        files = image(b"")
        directory = "interfaces/studio/"
        icons = directory + "src/assets.rs"
        files[icons] = b'''
        macro_rules! icons {
            ($($name:literal),*) => {[$(include_bytes!(concat!("../assets/icons/", $name, ".svg"))),*]};
        }
        icons!("one", "two");
        '''
        for name in ("one", "two"):
            files[directory + "assets/icons/" + name + ".svg"] = name.encode()
        ledger = self.accepted(files)
        self.assertEqual(len(ledger.splitlines()), 3)
        for name in ("one", "two"):
            self.assertIn(sha256(name.encode()).hexdigest().encode(), ledger)
        files[SRC] = b'#[cfg_attr(test, path="../tests/fixtures/a.txt")] mod private;'
        with self.assertRaises(ValueError):
            consumers.snapshot(files)
