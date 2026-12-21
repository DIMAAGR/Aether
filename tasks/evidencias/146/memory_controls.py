"""Offline AET-146 examples. No runtime, host probes, or lab admission side effects."""
import json
from pathlib import Path
import sys
import unittest
from collections import Counter

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "169"))
from bench_regimes import parse, summary

MIB = 1 << 20
GIB = 1 << 30


def admits_example(*, free, speculative, additional, worst, margin, pressure,
                   swap_growth, compressor_growth, compressor_control_max, complete):
    """Executable example of the proposed conservative budget, not runtime policy."""
    fields = (free, speculative, additional, worst, margin, swap_growth,
              compressor_growth, compressor_control_max)
    if not complete or any(type(value) is not int for value in fields):
        return False
    if min(free, speculative, worst, margin, compressor_control_max) < 0:
        return False
    if additional <= 0 or speculative > free:
        return False
    available = max(0, free - speculative - 2 * GIB)
    return (pressure == "Normal" and swap_growth <= 0
            and compressor_growth <= compressor_control_max
            and available >= additional * worst + margin)


class MemoryControls(unittest.TestCase):
    def test_existing_parser_preserves_shared_zero_and_absence(self):
        template = ("bench · quickcore · 0.10.13 (build 90) · PID 7 · pressão inicial Normal · "
                    "energia ao fim lowpowermode=0\n"
                    "bench phases_ns 0 10 20 30 40 50 60 70 420\n"
                    "bench maxima 4 9\nbench memory 600 500 {} 4 8 2 5\n"
                    "bench startup_ns=700 shutdown_ns=110\n")
        absent = parse(template.format("na"), "quickcore")[1]
        zero = parse(template.format("0"), "quickcore")[1]
        self.assertIsNone(absent["shared_bytes"])
        self.assertEqual(zero["shared_bytes"], 0)
        self.assertIsNone(summary([absent["shared_bytes"], zero["shared_bytes"]]))
        self.assertEqual(summary([zero["shared_bytes"]])["n"], 1)
        for wrong in (template.format("-1"), template.format("0").replace("600", "400"),
                      template.format("0").replace("maxima 4 9", "maxima 4 7")):
            with self.assertRaises(ValueError):
                parse(wrong, "quickcore")

    def test_individual_peaks_and_simultaneous_peaks_differ(self):
        samples = [(100, 50), (20, 120)]
        self.assertEqual(max(map(sum, samples)), 150)
        self.assertEqual(sum(map(max, zip(*samples))), 220)

    def test_shared_estimate_is_not_exact_intersection(self):
        first = {0, 1, 2, 3}
        second = {4, 5, 6, 7}
        # Same eight-page object view, but disjoint resident subsets.
        self.assertEqual(min(len(first), len(second)), 4)
        self.assertEqual(len(first & second), 0)

    def test_paired_increment_and_transient_cost(self):
        before = 200
        next_samples = [210, 400, 290, 280]
        after = 280
        self.assertEqual(after - before, 80)
        self.assertEqual(max(value - before for value in next_samples), 200)
        self.assertEqual(199 - before, -1)
        f0 = None
        self.assertIsNone(None if f0 is None else after - f0)

    def test_archive_coverage_without_reinventing_tree_totals(self):
        rows = [json.loads(line) for line in (HERE / "workers19.jsonl").read_text().splitlines()]
        counts = Counter((row["batch"], row["case"]) for row in rows)
        deltas = Counter((row["batch"], row["case"]) for row in rows
                         if row["worker"].get("cpu_ns") is not None)
        self.assertEqual(len(rows), 96)
        self.assertEqual(len(counts), 6)
        self.assertEqual(set(counts.values()), {16})
        self.assertEqual(set(deltas.values()), {10})
        # Archive is a per-role projection, no concurrent timestamped snapshots.
        self.assertTrue(all("start_ticks" not in row["worker"] for row in rows))

    def test_conservative_scale_budget(self):
        base = dict(free=4 * GIB, speculative=256 * MIB, additional=2,
                    worst=512 * MIB, margin=256 * MIB, pressure="Normal",
                    swap_growth=0, compressor_growth=0, compressor_control_max=0,
                    complete=True)
        self.assertTrue(admits_example(**base))
        for overrides in ({"additional": 4}, {"pressure": "Warning"},
                          {"pressure": "Critical"}, {"swap_growth": 1},
                          {"compressor_growth": 1}, {"free": None},
                          {"worst": None}, {"complete": False},
                          {"speculative": 5 * GIB}, {"worst": -1}):
            with self.subTest(overrides=overrides):
                self.assertFalse(admits_example(**(base | overrides)))
        # Subtracting speculative prevents counting it twice as free headroom.
        exact = base | {"free": 2 * GIB + 2 * base["worst"] + base["margin"]}
        self.assertFalse(admits_example(**exact))
        self.assertTrue(admits_example(**(exact | {"speculative": 0})))


if __name__ == "__main__":
    unittest.main(verbosity=2)
