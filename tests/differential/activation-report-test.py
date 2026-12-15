"""Counter arithmetic and rejection controls, independent of an Android run."""
import json
from pathlib import Path
import runpy
import unittest

report = runpy.run_path(str(Path(__file__).with_name("activation-report.py")))
intervals = report["activity_intervals"]


def sample(event, **values):
    record = dict(event=event, pid=87, start_ticks=9, timebase=[125, 3],
                  monotonic_ns=10, user_ticks=7, system_ticks=1, idle_wakeups=3,
                  interrupt_wakeups=0, pageins=0, resident_bytes=1, footprint_bytes=2)
    record.update(values)
    return json.dumps(record)


class ActivityIntervals(unittest.TestCase):
    def test_launch_clock_preserves_preparation_and_missing_callbacks(self):
        timeline = report["timeline"]
        request = sample("launch.prepare", monotonic_ns=40)
        rows = list(timeline([request, sample("worker.shell.started"),
                              sample("managed.spawn"), sample("shell.spawn", monotonic_ns=53)]))
        self.assertEqual([r["from_launch_ns"] for r in rows], [-30, 0, 13])
        for invalid in ([], [request, request]):
            with self.assertRaises(ValueError):
                list(timeline(invalid))

    def test_partial_session_keeps_only_observed_deltas(self):
        first = sample("activity.spawn")
        second = sample("activity.application.observed", user_ticks=10, monotonic_ns=150)
        third = sample("activity.create.observed", user_ticks=10, system_ticks=7,
                       monotonic_ns=500, interrupt_wakeups=2, resident_bytes=42)
        a, b = intervals([first, sample("shell.wait.end", pid=42), second, third])
        self.assertEqual((a["cpu_ns"], a["observed_ns"]), (125, 140))
        self.assertEqual((b["cpu_ns"], b["observed_ns"]), (250, 350))
        self.assertEqual((b["interrupt_wakeups"], b["resident_bytes"]), (2, 42))

    def test_missing_or_inconsistent_samples(self):
        first = sample("activity.spawn")
        for change in (dict(pid=17), dict(start_ticks=1), dict(monotonic_ns=9),
                       dict(timebase=[1, 1]), dict(user_ticks=0)):
            with self.assertRaises(ValueError):
                list(intervals([first, sample("activity.application.observed", **change)]))
        with self.assertRaises(ValueError):
            list(intervals([sample("activity.application.observed")]))
        with self.assertRaises(ValueError):
            list(intervals([first, first]))
        last = json.dumps(dict(event="activity.resume.observed", pid=87, monotonic_ns=220))
        row, = intervals([first, last])
        self.assertEqual(row["counters"], "unavailable")
        self.assertNotIn("cpu_ns", row)


if __name__ == "__main__":
    unittest.main()
