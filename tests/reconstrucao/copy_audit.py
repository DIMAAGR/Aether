"""Synthetic history and current snapshots only. Do not rewrite phase-one sources."""
from dataclasses import replace
import unittest

from tools.architecture import duplicates as audit


def sample(name, path="unit.rs", first=1, key="e", size=49):
    return audit.Body(path, first, first + 1, name, size, (name[0] + key) * 32, key * 64, False)


class CopyAudit(unittest.TestCase):
    def test_normalization(self):
        def body(path="one.rs", name="x", number=5, op="+", declare=True, extra=""):
            tokens = [("punctuation", b"{")]
            tokens += [("identifier", name.encode()), ("open", b"("), ("close", b")"),
                       ("punctuation", b";")] * 9
            if declare:
                tokens.append(("let", b"let"))
            tokens += [("identifier", b"a"), ("operator", b"="),
                       ("integer_literal", str(number).encode()), ("operator", op.encode()),
                       ("integer_literal", b"2"), ("punctuation", b";")]
            if extra:
                tokens.append(("line_comment", extra.encode()))
            tokens.append(("punctuation", b"}"))
            line = 1 + extra.count("\n")
            return audit.Body(path, line, line, "f", *audit.fingerprint(tokens), False)
        a = body()
        b = body("two.rs", extra="\n\n// elsewhere\n")
        self.assertEqual((a.size, b.size, b.first), (45, 45, 4))
        self.assertEqual((a.text, a.shape), (b.text, b.shape))
        self.assertEqual(body(extra="// ignored").text, a.text)
        c = body(name="y", number=7)
        self.assertNotEqual(a.text, c.text)
        self.assertEqual(a.shape, c.shape)
        self.assertNotEqual(a.shape, body(op="-").shape)
        self.assertNotEqual(a.shape, body(name="Ok").shape)
        short = body(declare=False)
        self.assertEqual(short.size, 44)
        self.assertFalse(audit.group([short, short]).active)
        rows = audit.group([a, b])
        self.assertEqual([k[1] for k in rows.active], ["T"])
        self.assertEqual([k[1] for k in rows.suppressed], ["E"])
        self.assertEqual({k[1] for k in audit.group([a, b, c]).active}, {"E", "T"})
        invalid = replace(a, error=True)
        self.assertFalse(audit.group([invalid, invalid]).active)

    def test_membership(self):
        a, b = sample("a"), sample("b", first=4)
        table = [["E7", "rust", "2", "2", "49", "1:1-2:a,1:4-5:b"]]
        index = {"1:1-2:a": a, "1:4-5:b": b}
        old = audit.group(index.values())
        history = audit.link(table, index, old)
        key = next(iter(history))
        self.assertEqual(history[key], "E7")
        for invalid in ([], table * 2, [table[0][:-1] + ["1:1-2:a,1:1-2:a"]],
                        [table[0][:-1] + ["1:1-2:a,1:7-9:b"]]):
            with self.assertRaises(ValueError):
                audit.link(invalid, index, old)
        with self.assertRaises(ValueError):
            audit.group([a, replace(b, shape="e" * 24 + "0" * 40)])
        for rows, state in (([], "absent"), ([a], "single"), ([a, b], "group"),
                            ([a, b, sample("c")], "group"), ([a, a], "suppressed")):
            result = audit.compare(key, old.active[key], audit.group(rows))
            self.assertEqual(result["signature"], state)
            self.assertEqual(len(result["hits"]), len(rows))
        with self.assertRaises(ValueError):
            audit.calibrate([a, b], [a], {"unit.rs"})

    def test_drift(self):
        old = [sample(n, first=i) for i, n in enumerate("abc", 1)]
        key = next(iter(audit.group(old).active))
        def check(rows, wanted):
            result = audit.compare(key, old, audit.group(rows))
            self.assertEqual(result["lineage"], wanted)
        moved = [sample(n, "unit/child.rs", i, "d", 52) for i, n in enumerate("abc", 10)]
        check(moved, "possible-successor")
        check([*old[:2], moved[2]], "partial")
        check([*moved, sample("a", "unit/next.rs")], "unresolved")
        check([replace(r, path="outside.rs") for r in moved], "unresolved")
        check([replace(r, size=12) for r in moved], "below-threshold")
        check([replace(r, error=True) for r in moved], "unresolved")
        check([replace(r, first=r.first + 5) for r in old], "retained")
