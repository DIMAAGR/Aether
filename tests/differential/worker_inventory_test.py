"""Isolated controls for Counter replay, with no host or Android process."""
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from worker_inventory import group, manifest, measurements, runtime, transactions


class InventoryTest(unittest.TestCase):
    start = dict(event="worker.managed.started", pid=21, monotonic_ns=10,
                 timebase=[125, 3], start_ticks=3, user_ticks=5, system_ticks=3, threads=8)
    sample = dict(start, event="worker.managed.before_cleanup", monotonic_ns=1200,
                  user_ticks=17, system_ticks=6, threads=2)
    end = dict(event="worker.managed.already_exited.reaped", pid=21, monotonic_ns=1300, returncode=0)

    def test_pair_and_missing(self):
        for rows in ([self.start], [self.start, self.sample]):
            worker = group([*rows, self.end])[21]
            measurements(worker, 1)
            self.assertEqual(worker["max_observed"], dict(threads=8))
            if len(rows) == 1:
                self.assertIsNone(worker["delta"])
            else:
                self.assertEqual(worker["delta"], dict(wall_ns=1190, user_ns=500, system_ns=125))

    def test_energy_observation_pair_is_optional_and_monotone(self):
        for first, last, expected in (({}, {}, None), ({"energy_nj": 0}, {}, None),
                                      ({"energy_nj": 10}, {"energy_nj": 10}, 0),
                                      ({"energy_nj": 0}, {"energy_nj": 42}, 42)):
            worker = group([dict(self.start, **first), dict(self.sample, **last), self.end])[21]
            measurements(worker, 1)
            self.assertEqual(worker["delta"].get("energy_nj"), expected)
        for invalid in (-1, True, "42", 2**64, 4):
            middle = dict(self.sample, monotonic_ns=100, user_ticks=5, system_ticks=3)
            worker = group([dict(self.start, energy_nj=5), middle,
                            dict(self.sample, energy_nj=invalid), self.end])[21]
            with self.assertRaises(ValueError):
                measurements(worker, 1)

    def test_identity_and_order(self):
        for rows in ([self.start], [self.start, self.end, self.sample],
                     [self.start, self.start, self.end], [self.start, dict(self.end, pid=25)],
                     [self.start, dict(self.end, event="worker.other.reaped")]):
            with self.assertRaises(ValueError):
                group(rows)
        for change in (dict(start_ticks=4), dict(monotonic_ns=7),
                       dict(timebase=[1, 1]), dict(system_ticks=2)):
            with self.assertRaises(ValueError):
                measurements(group([self.start, dict(self.sample, **change), self.end])[21], 1)

    def test_binder(self):
        workers = group([self.start, self.end])
        first = "binder-first us=33 pid=21 role=system name=x code=1 since_offer_us=20"
        offers = ["binder-offer us=13 pid=21 name=x", "binder-offer us=14 pid=21 name=y"]
        transactions([*offers, first], workers)
        self.assertEqual(workers[21]["first_dispatches"], [[33, "system", "x", 1, 21]])
        for bad in ([first], offers, [*offers, first[:-1]], [*offers, *offers],
                    ["binder-offer ???"], [*offers, "binder-first ???"]):
            with self.assertRaises(ValueError):
                transactions(bad, group([self.start, self.end]))

    def test_projections_and_runtime(self):
        with TemporaryDirectory() as tmp:
            path = Path(tmp)
            digest = "a" * 64
            f = path / "manifest.txt"
            f.write_text(f"file /system/a.jar {digest}\nfile /data/b.so {digest}\nfile /system/d.so ?")
            self.assertEqual(manifest(f), {("/system/a.jar", digest)})
            (path / "managed.stdout").touch()
            (path / "managed.stderr").write_text(
                "01 02 21 4 W nativeloader: Load liba.so using system: ok\n"
                "01 02 23 4 W nativeloader: Load libb.so using system: ok\n"
                "01 02 21 4 W nativeloader: Load libc.so using system: error\n")
            worker = group([self.start, self.end])[21]
            runtime(path, worker)
            self.assertEqual(worker["art"]["native_load_ok"], ["liba.so"])
            self.assertFalse(worker["art"]["runtime_log"])


if __name__ == "__main__":
    unittest.main()
