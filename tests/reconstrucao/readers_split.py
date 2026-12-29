"""AET-245. Synthetic allocation journals, no process or symbolication tools."""
import json
from pathlib import Path
import runpy
import sys
import tempfile
import unittest
from unittest.mock import patch
from weakref import WeakSet

from tools.profile import collect


class ReadersSplit(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.path = Path(tmp.name) / "alloc.jsonl"
        self.addresses = []

    def read(self, rows, symbols=None):
        with self.path.open("w", encoding="utf8") as out:
            for row in rows:
                out.write(json.dumps(row) + "\n")
            out.write("\n{")

        def resolve(exe, load, addresses):
            self.addresses.extend(addresses)
            return {a: symbols[a] for a in addresses if symbols and a in symbols}

        with patch.object(collect, "resolve_atos", resolve), patch.object(
            collect, "demangle_batch", return_value={"_Rtest": "aether::binder"}
        ):
            return collect.parse_alloc_jsonl(self.path, 100)

    def test_legacy(self):
        self.assertEqual(collect.parse_alloc_jsonl(self.path), {})
        meta = dict(ev="meta", t0_ns=5, bt_min=16)
        end = dict(ev="exit", dropped_stacks=1, dropped_allocs=2, buckets=[{"ab": 16}])
        row = dict(ev="sample", t_ns=1000005, live=16, peak=16, alloc=16, free=0, count=1)
        result = self.read([
            meta, {"ev": "stack", "id": 2, "frames": ["A"]},
            dict(ev="alloc", id=1, sid=2, sz=16, t_ns=6), row,
            dict(ev="survivor", id=1, sid=2, sz=16, t_ns=6), end,
        ], {"A": "_Rtest (in fake) (file.rs:9)"})
        frame = dict(addr="A", fn="aether::binder", loc="file.rs:9", raw="aether::binder file.rs:9")
        self.assertEqual(result, {
            "meta": meta, "exit": end, "buckets": [{"label": "<=64B", "ab": 16}],
            "samples": [dict(t_ms=1.0, live=16, peak=16, alloc=16, free=0, count=1)],
            "top_alloc_stacks": [dict(
                sid=2, subsystem="binder", top_fn="aether::binder", top_loc="file.rs:9",
                frames=[frame], alloc_bytes=16, alloc_count=1, free_bytes=0, free_count=0,
                live_bytes_end=16, live_count_end=1, peak_bytes=16, survivor_bytes=16,
                survivor_count=1)],
            "survivor_total_bytes": 16, "survivor_total_count": 1,
        })
        rows = [dict(row, t_ns=i, live=i % 2) for i in range(502)]
        rows[-1]["live"] = 0
        self.assertEqual(len(self.read(rows[:499])["samples"]), 499)
        series = self.read([dict(meta, t0_ns=0), *rows])["samples"]
        self.assertEqual([p["t_ms"] for p in series],
                         [i / 1e6 for i in [*range(1, 500, 2), 500, 501]])
        with patch.object(sys, "path", [str(Path(collect.__file__).parent), *sys.path]):
            script = runpy.run_path(collect.__file__)
            self.assertEqual(script["parse_alloc_jsonl"](self.path), self.read([dict(meta, t0_ns=0), *rows]))
        self.assertTrue(hasattr(collect, "readers"))
        self.assertEqual(collect.readers.__name__, "tools.profile.readers")

    def test_retention(self):
        class Token:
            pass

        # Only journal IDs carry a weak-referenceable token. Neither symbol
        # names nor stack IDs should determine how many of them remain live.
        loads = json.loads
        live = WeakSet()
        peak = 0

        def decode(line):
            nonlocal peak
            record = loads(line)
            if record["ev"] in ("alloc", "survivor"):
                record["id"] = token = Token()
                live.add(token)
                peak = max(peak, len(live))
            return record

        rows = [dict(ev=kind, sid=1, sz=8, id=i, t_ns=i)
                for i in range(128) for kind in ("alloc", "free", "free")]
        rows += [dict(ev="survivor", id=i, sid=9, sz=8, t_ns=i) for i in range(128)]
        with patch.object(json, "loads", decode):
            result = self.read(rows)
        self.assertEqual(result["exit"], {})
        self.assertEqual((result["survivor_total_count"], result["survivor_total_bytes"]), (128, 1024))
        stack, = result["top_alloc_stacks"]
        self.assertEqual((stack["alloc_count"], stack["free_count"], stack["live_bytes_end"],
                          stack["survivor_count"]), (128, 256, 0, 0))
        print(f"peak live synthetic IDs: {peak}")
        self.assertLessEqual(peak, 2, peak)

    def test_resolution(self):
        rows = [dict(ev="stack", id=i, frames=[str(i), "shared"]) for i in range(1, 124)]
        rows += [dict(ev="alloc", id=i, sid=i, sz=8, t_ns=i) for i in range(122)]
        rows += [dict(ev="stack", id=2, frames=["shared"] * 16 + ["late"]),
                 dict(ev="alloc", id=122, sid=121, sz=4, t_ns=122),
                 dict(ev="survivor", id=119, sid=119, sz=8, t_ns=119)]
        result = self.read(rows, {"late": "_Rtest (in fake)"})
        top = result["top_alloc_stacks"]
        self.assertEqual([s["sid"] for s in top], [121, *range(119)])
        self.assertEqual(result["survivor_total_bytes"], 8)
        self.assertEqual((top[0]["top_fn"], top[1]["top_fn"], top[1]["frames"]), ("121", "?", []))
        self.assertEqual((top[3]["top_fn"], len(top[3]["frames"])), ("aether::binder", 16))
        print(f"addresses for symbolication: {len(self.addresses)}")
        self.assertEqual(self.addresses, sorted({"121", "1", "late", "shared"}
                                               | {str(i) for i in range(3, 119)}))
