"""Synthetic observations only. No host performance is measured here."""
from dataclasses import replace
from math import sqrt
import unittest


def row(block, *, elapsed=1000, **changes):
    from .bench_report import Sample
    base = Sample("capability", "cold-01", block, "R", 1, elapsed, 1, 400, 64, 2, 0, block * 100000)
    return replace(base, **changes)


def pairs(count, base=1000, candidate=1001, mode="D"):
    schedule = [(i, "RXXR" if i % 2 == 0 else "XRRX") for i in range(count)]
    rows = [row(i, mode="R" if tag == "R" else mode,
                elapsed=base if tag == "R" else candidate, started=i * 100000 + j * 20000)
            for i, order in schedule for j, tag in enumerate(order)]
    return schedule, rows


class BenchContract(unittest.TestCase):
    def test_distribution(self):
        from .bench_report import summarize
        result = summarize([row(i, elapsed=v) for i, v in enumerate((800, 400, 400, 800))])
        self.assertEqual((result["min_ns"], result["median_ns"], result["max_ns"]), (400, 600, 800))
        self.assertEqual(result["mean_ns"], 600)
        self.assertAlmostEqual(result["stdev_ns"], sqrt(160000 / 3))
        self.assertAlmostEqual(result["ops_per_s"], 4e9 / 2400)
        self.assertEqual((result["cpu_ns"], result["peak_bytes"], result["allocations"]), (1600, 64, 8))
        self.assertIsNone(summarize([row(0)])["stdev_ns"])
        with self.assertRaises(ValueError):
            summarize([])

    def test_tail(self):
        from .bench_report import summarize
        samples = [row(i, elapsed=1000+i) for i in range(2000)]
        for count, key, expected in [(200, "p90", 1179), (400, "p95", 1379), (2000, "p99", 2979)]:
            self.assertIsNone(summarize(samples[:count-1])[key + "_ns"])
            self.assertEqual(summarize(samples[:count])[key + "_ns"], expected)
        # Invert the exact binomial tails at n=400: one-based ranks 371 and 389.
        self.assertEqual(summarize(samples[:400])["p95_ci_ns"], (1370, 1388))
        self.assertEqual(summarize(samples[:400], limit_ns=1380)["timing"], "inconclusive")
        constant = [row(i) for i in range(400)]
        self.assertEqual(summarize(constant, limit_ns=1000)["p95_ci_ns"], (1000, 1000))
        self.assertEqual(summarize(constant, limit_ns=1000)["timing"], "outside")
        self.assertEqual(summarize(constant, limit_ns=1001)["timing"], "within")
        self.assertEqual(summarize(constant[:399], limit_ns=1001)["timing"], "inconclusive")

    def test_units(self):
        from .bench_report import summarize
        samples = [row(i, iterations=10) for i in range(400)]
        summary = summarize(samples, limit_ns=101, memory_limit=64)
        self.assertEqual((summary["operations"], summary["independent"]), (4000, 400))
        self.assertEqual(summary["mean_ns"], 100)
        self.assertEqual(summary["timing"], "inconclusive")
        self.assertEqual(summary["memory"], "within")
        self.assertEqual(summarize(samples, memory_limit=63)["memory"], "outside")
        self.assertIsNone(summary["p95_ns"])
        for bad in ({"elapsed": 99}, {"clock": 0}, {"iterations": 0}, {"peak": None},
                    {"cpu": -1}, {"allocations": True}, {"elapsed": 2**64}, {"lost": 1}):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                summarize([row(0, **bad)])

    def test_pairs(self):
        from .bench_report import compare
        for mode, candidate, expected in (("D", 1001, "within"), ("D", 1002, "outside"),
                                           ("A", 1010, "within"), ("P", 1050, "within"),
                                           ("T", 1200, "reported")):
            report = compare(*pairs(30, candidate=candidate, mode=mode), seed=42)
            self.assertEqual(report["overhead"], expected)
            self.assertAlmostEqual(report["mean_ratio"], (candidate - 1000) / 1000)
        self.assertLess(compare(*pairs(30, 1001, 1000), seed=42)["mean_ratio"], 0)
        self.assertEqual(compare(*pairs(29), seed=42)["overhead"], "inconclusive")
        plan, rows = pairs(30)
        rows = [replace(r, elapsed=1300 if r.block % 2 else 700) if r.mode == "D" else r for r in rows]
        result = compare(plan, rows, seed=42)
        self.assertEqual(result["overhead"], "inconclusive")
        self.assertEqual(result, compare(plan, rows, seed=42))

    def test_rejection(self):
        from .bench_report import compare, summarize
        plan, rows = pairs(30)
        for changes in ({"mode": "A"}, {"population": "warm"}, {"operation": "lookup"},
                        {"iterations": 2}, {"block": 3}, {"lost": 1}, {"cpu": None},
                        {"elapsed": 0}, {"clock": 50}):
            with self.subTest(changes=changes), self.assertRaises(ValueError):
                compare(plan, [rows[0], replace(rows[1], **changes), *rows[2:]], seed=42)
        for order, sample in ((plan[1:], rows[4:]), (plan, rows[:-1]), (plan, rows + rows[:4]),
                              ([(0, "RRXX"), *plan[1:]], rows), (plan, list(reversed(rows)))):
            with self.assertRaises(ValueError):
                compare(order, sample, seed=42)
        with self.assertRaises(ValueError):
            summarize([row(0), row(0)])

    def test_intervals(self):
        from .bench_report import compare, summarize
        self.assertEqual(summarize([row(0), row(1, started=1000)])["operations"], 2)
        for start in (0, 999, 2**64 - 1):
            with self.assertRaises(ValueError):
                summarize([row(0), row(1, started=start)])
        plan, rows = pairs(30)
        rows[2] = rows[1]
        with self.assertRaises(ValueError):
            compare(plan, rows, seed=7)

    def test_resources(self):
        from .bench_report import compare
        plan, rows = pairs(30, candidate=1000)
        rows = [replace(r, peak=127, cpu=510, allocations=4) if r.mode == "D" else r for r in rows]
        result = compare(plan, rows, seed=7)
        self.assertEqual(result["blocks"], 30)
        self.assertEqual(result["resources"]["D"], dict(peak_bytes=127, cpu_ns=30600,
                                                       allocations=240, operations=60))
        self.assertEqual(result["resources"]["R"], dict(peak_bytes=64, cpu_ns=24000,
                                                       allocations=120, operations=60))
