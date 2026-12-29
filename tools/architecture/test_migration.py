"""Physical migration tests use synthetic rows and an inert Git index."""
import io
import unittest

from tools.architecture import migration


def row(name, targets):
    return {"origem": name, "destinos": targets, "tarefa": "AET-248",
            "responsabilidade": "session", "controle": "fixture",
            "decisão": "redistribuir"}


class MigrationTests(unittest.TestCase):
    def test_origins(self):
        base = [{"caminho": "a"}, {"caminho": "b"}]
        a, b = row("a", "common"), row("b", "common")
        self.assertEqual(len(migration.plan(base, [a, b], [])), 2)
        for invalid in [[a, a], [a], [a, b, row("c", "extra")],
                        [a, row("b", "common,common")],
                        *[[a, {**b, key: " "}] for key in
                          ("responsabilidade", "tarefa", "controle", "decisão")]]:
            with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                migration.plan(base, invalid, [])
        with self.assertRaises(ValueError):
            migration.plan(base + base, [a, b], [])

    def test_coverage(self):
        names = ["a", "b", "c", "d", "e"]
        base = [{"caminho": name} for name in names]
        moves = [row("a", "a,child"), row("b", "shared,x"), row("c", "z"),
                 row("d", "shared"), row("e", "shared")]
        new = [{"destino": "new", "tarefa": "AET-244", "responsabilidade": "capture"}]
        planned = migration.plan(base, moves, new)
        found, extra = migration.compare(planned, {"a", "child", "shared", "e", "other"})
        self.assertEqual([(item.origin, status, missing) for item, status, missing in found],
                         [("a", "present", ()), ("b", "partial", ("x",)),
                          ("c", "missing", ("z",)), ("d", "present", ()),
                          ("e", "coexists", ()), (None, "missing", ("new",))])
        self.assertEqual(extra, {"other"})

    def test_paths(self):
        base = [{"caminho": "a"}]
        for target in ("../x", "/b", "b/../c", "./b", "b//c", "b,", "b/", "b\\c", ""):
            with self.subTest(target=target), self.assertRaises(ValueError):
                migration.plan(base, [row("a", target)], [])
        new = {"destino": "b", "tarefa": "AET-244", "responsabilidade": "capture"}
        for targets, additions in [("b", [new]), ("c", [new, new])]:
            with self.assertRaises(ValueError):
                migration.plan(base, [row("a", targets)], additions)
        self.assertEqual(migration.tracked(b"100755 abc 0\tx y\0"), {"x y"})
        for data in (b"120000 abc 0\tx\0", b"100644 abc 2\tx\0", b"100644 abc 0\tx"):
            with self.assertRaises(ValueError):
                migration.tracked(data)

    def test_report(self):
        base = [{"caminho": "a"}]
        out = io.StringIO()
        planned = migration.plan(base, [row("a", "b")], [])
        self.assertEqual(migration.report(planned, {"b"}, out), 0)
        self.assertIn("present", out.getvalue())
        with self.assertRaises(ValueError):
            migration.plan(base, [dict(row("a", "b"), tarefa="no-owner")], [])
        for current in ({"a"}, {"a", "b"}, {"b", "c"}):
            out = io.StringIO()
            self.assertEqual(migration.report(planned, current, out), 1)
            self.assertNotEqual(out.getvalue().strip(), "")
        self.assertIn("unmapped", out.getvalue())

    def test_supplement(self):
        base = [{"caminho": "a"}]
        moves = [row("a", "b")]
        new = {"destino": "c", "tarefa": "AET-245", "responsabilidade": "control"}
        later = dict(new, destino="d")
        for target in ("a", "b", "c", "../outside"):
            with self.assertRaises(ValueError):
                migration.plan(base, moves, [new], [dict(later, destino=target)])
        items = migration.plan(base, moves, [new], [later])
        found, extra = migration.compare(items, {
            "b", "c", "tests/reconstrucao/new.py",
            "docs/research/reconstrucao/revisao.md", "docs/research/reconstrucao/run.rs",
            "tests/legacy.py", "src/new.rs", "tasks/242-governanca-arquitetural.md"})
        self.assertEqual(found[2][1:], ("missing", ("d",)))
        self.assertEqual([entry.action for entry, result, _ in found if result == "excluded"],
                         ["docs", "tasks", "tests"])
        self.assertEqual(extra, {"tests/legacy.py", "src/new.rs", "docs/research/reconstrucao/run.rs"})
        self.assertEqual(migration.exclusion("tests/reconstrucao/new.py"), "tests")
        self.assertEqual(migration.exclusion("tasks/242-governanca-arquitetural.md"), "tasks")
        self.assertIsNone(migration.exclusion("tasks/257-new.md"))
