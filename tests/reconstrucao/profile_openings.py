"""AET-245. Order and compare v2 opening reports without inventing values."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from .selecao import ROOT

TOOL = ROOT / "tools/profile/openings.py"
LOSS = dict(full="0", disconnected="0", invalid="0", depth="0")


def header(mode, **changes):
    return dict(v=2, session="1", generation="2", process="3", pid=4, closed=True, fragmented=False,
                loss=dict(LOSS), mode=mode, expired=False, discarded="0") | changes


def method(name, calls, total, own, longest, line=1, **changes):
    row = dict(name=name, module="core/app", file="src/core/app.rs", line=line, calls=str(calls),
               errors="0", unclassified="0", bytes="0", total_ns=str(total), max_ns=str(longest))
    if own != "absent":
        row["exclusive_ns"] = None if own is None else str(own)
    return row | changes


def grouped(*methods, **changes):
    return header("Aggregate", methods=list(methods), **changes)


def event(name, start, end, own, critical, outcome="Ok"):
    return dict(name=name, module="core/app", file="src/core/app.rs", line=1, thread="1", trace="1",
                span=str(end), parent=None, start_ns=str(start), end_ns=str(end), bytes="0",
                inclusive_ns=str(end - start), exclusive_ns=own, critical_ns=critical,
                cpu_ns=None, wait_ns=None, allocations=None, outcome=outcome)


class Openings(unittest.TestCase):
    def tool(self, *reports, options=(), code=0):
        with tempfile.TemporaryDirectory() as temp:
            paths = []
            for index, report in enumerate(reports):
                path = Path(temp, f"{index}.json")
                path.write_text(report if isinstance(report, str) else json.dumps(report))
                paths.append(str(path))
            answer = subprocess.run([sys.executable, "-I", str(TOOL), *paths, *options],
                                    capture_output=True, text=True, timeout=10)
        self.assertEqual(answer.returncode, code, answer.stderr)
        return answer

    def rows(self, *reports, options=()):
        return json.loads(self.tool(*reports, options=[*options, "--json"]).stdout)

    def test_order(self):
        report = grouped(method("a", 9, 50_000, 5_000, 6_000), method("b", 1, 40_000, 40_000, 40_000),
                         method("c", 2, 90_000, None, 45_000))
        for key, order in [("total", "cab"), ("exclusive", "bac"), ("max", "cba"), ("calls", "acb")]:
            found = self.rows(report, options=["--sort", key])
            self.assertEqual("".join(r["name"] for r in found["methods"]), order, key)
        self.assertEqual([r["exclusive_ns"] for r in found["methods"]], [5_000, None, 40_000])
        # No report in this mode states a critical path. Ties keep the key order.
        self.assertEqual([r["name"] for r in self.rows(report, options=["--sort", "critical"])["methods"]],
                         ["a", "b", "c"])
        text = self.tool(report, options=["--sort", "exclusive"]).stdout
        self.assertIn("?", next(line for line in text.splitlines() if line.startswith("c ")))
        self.assertNotIn("90000", text)

    def test_events(self):
        report = header("Detailed", events=[event("a", 0, 7, "7", "3"), event("a", 10, 30, "20", "20", "Error"),
                                            event("b", 1, 2, None, None, "Returned")])
        a, b = self.rows(report)["methods"]
        self.assertEqual([a[k] for k in ("calls", "errors", "total_ns", "exclusive_ns", "critical_ns", "max_ns")],
                         [2, 1, 27, 27, 23, 20])
        # An unknown outcome is not a success and an unknown own time is not zero.
        self.assertEqual([b[k] for k in ("errors", "exclusive_ns", "critical_ns")], [None, None, None])

    def test_compare(self):
        before = grouped(method("worse", 1, 10_000, 10_000, 10_000, line=3), method("better", 4, 9_000, 9_000, 3_000),
                         method("old", 1, 5_000, "absent", 5_000), method("gone", 1, 1_000, 1_000, 1_000))
        after = grouped(method("worse", 2, 25_000, 4_000, 20_000, line=8), method("better", 4, 6_000, 6_000, 2_000),
                        method("old", 1, 5_000, 5_000, 5_000), method("new", 1, 80_000, 80_000, 80_000))
        found = self.rows(before, after)
        self.assertEqual([r["name"] for r in found["regressions"]], ["worse"])
        worse = found["regressions"][0]
        # A moved line is the same method. The change keeps its sign.
        self.assertEqual((worse["before"], worse["after"], worse["change"]), (10_000, 25_000, 15_000))
        self.assertEqual((found["appeared"], found["gone"]), (["new"], ["gone"]))
        own = self.rows(before, after, options=["--sort", "exclusive"])
        self.assertEqual(own["regressions"], [])
        self.assertEqual(own["unknown"], ["old"])

    def test_incomplete(self):
        whole = grouped(method("a", 1, 10, 10, 10))
        for change in (dict(fragmented=True), dict(expired=True), dict(discarded="1"), dict(closed=False),
                       dict(loss=LOSS | dict(full="2"))):
            partial = grouped(method("a", 5, 90, None, 50), **change)
            found = self.rows(whole, partial)
            self.assertFalse(found["comparable"])
            self.assertEqual((found["regressions"], found["unknown"]), ([], ["a"]))
            self.assertIn("incomplete", self.tool(whole, partial).stdout)

    def test_refused(self):
        good = grouped(method("a", 1, 10, 10, 10))
        private = "PRIVATE_MARKER"
        for bad in ("{", "[]", json.dumps(good | dict(v=3)), json.dumps(good | dict(v=1)),
                    json.dumps(good | dict(methods=[method("a\\u001b" + private, 1, 1, 1, 1)])),
                    json.dumps(good | dict(methods=[method("/" + private, 1, 1, 1, 1)])),
                    json.dumps(good | dict(methods=[method("a", -1, 1, 1, 1)])),
                    json.dumps(good | dict(methods=[method("a", 1, 1, 1, 1) | dict(total_ns=None)])),
                    json.dumps({k: v for k, v in good.items() if k != "loss"})):
            answer = self.tool(good, bad, code=1)
            self.assertEqual(answer.stdout, "")
            self.assertEqual(len(answer.stderr.splitlines()), 1)
            self.assertNotIn(private, answer.stderr)
        self.tool(good, good, good, code=2)

    def test_real_export(self):
        from .profile_gate import compile_and_run
        from .profile_tree import CAPTURE

        before, after, lost = compile_and_run(CAPTURE + r"""
fn main() {
    for (mode, cost, events) in [(Mode::Aggregate, 4000, 64), (Mode::Detailed, 9000, 64), (Mode::Detailed, 9000, 1)] {
        let capture = begin(mode, Limits { events, ..Limits::default() });
        profile::observe(&capture, 1, 1, || stages::timed("outer", || {
            tick(1000);
            stages::timed_result("inner", 0, || { tick(cost); Ok::<_, ()>(()) })
        })).unwrap();
        show(capture);
    }
}
""")
        # Both modes of the real exporter reach the same table.
        own = self.rows(before, after, options=["--sort", "exclusive"])
        self.assertTrue(own["comparable"])
        self.assertEqual([(r["name"], r["change"]) for r in own["regressions"]], [("inner", 5000)])
        total = self.rows(before, after)
        self.assertEqual([r["name"] for r in total["regressions"]], ["inner", "outer"])
        self.assertEqual(self.rows(after, options=["--sort", "critical"])["methods"][0]["critical_ns"], 9000)
        self.assertFalse(self.rows(before, lost)["comparable"])
