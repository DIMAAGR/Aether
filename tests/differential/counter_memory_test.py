import os
import unittest
from unittest.mock import patch

from counter_memory import born, identity, sample, summarize


class CounterMemory(unittest.TestCase):
    def test_no_pid_reuse(self):
        self.assertIsNone(identity(os.getpid(), 1))
        self.assertIsNone(identity(os.getpid(), None))
        with patch("counter_memory.identity", side_effect=[{"resident": 200}, None]):
            self.assertFalse(sample({8: ("authority", 99)}, {}, 0)["workers"])

    def test_residence_and_steady_interval(self):
        def row(second, pid, cpu):
            return dict(ns=second * 10**9, workers={"managed": dict(pid=pid, wired=1, resident=20,
                        footprint=100-second, user=cpu, system=0, idle_wakeups=second)})
        rows = [row(0, 17, 0), row(5, 17, 80), row(7, 17, 90)]
        data = summarize(rows, 10**9, 8*10**9)["managed"]
        self.assertEqual(data["steady"]["cpu_ticks"], 10)
        self.assertEqual(data["peak_sampled"]["footprint"], 100)
        self.assertEqual(data["steady"]["footprint"], 93)
        for bad in (row(8, 18, 95), row(8, 17, 30)):
            with self.assertRaises(ValueError):
                summarize(rows+[bad], 10**9, 9*10**9)

    def test_lifetime(self):
        events = [dict(event="worker.managed.started", pid=1, start_ticks=8),
                  dict(event="worker.installer.started", pid=2, start_ticks=9),
                  dict(event="worker.managed.already_exited.reaped", pid=1)]
        self.assertEqual(born(events), {2: ("installer", 9)})


if __name__ == "__main__":
    unittest.main()
