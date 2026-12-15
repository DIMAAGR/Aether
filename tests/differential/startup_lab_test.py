"""Offline checks for the distinct timing and lifecycle oracles."""
import unittest
from unittest.mock import patch
import io
import json

from startup_breakdown import timeline
from startup_lab import EVENTS, PACKAGE, guest_events, summary, stop_reference


def trace(warm=False):
    lines = [] if warm else [f"10.000000 12 13 I am_proc_start: [0,70,10000,{PACKAGE},activity]"]
    for n, event in enumerate(EVENTS[int(warm):], 1):
        lines.append(f"10.{n}00000 70 70 I AetherActivityProbe: {event}")
    return "\n".join(lines)


class Lab(unittest.TestCase):
    @patch("startup_lab.run")
    def test_stop_requires_owned_serial_and_acknowledgement(self, run):
        for answers in (["other"], [""], ["owned", "missing"]):
            run.side_effect = answers
            output = io.StringIO()
            with self.assertRaises(RuntimeError):
                stop_reference(output, "owned")
            self.assertEqual(json.loads(output.getvalue())["ok"], 0)
        run.side_effect = ["owned", "owned encerrado"]
        output = io.StringIO()
        stop_reference(output, "owned")
        self.assertEqual(json.loads(output.getvalue())["ok"], 1)

    def test_cached_requires_same_process_without_application(self):
        self.assertEqual(guest_events(trace(), None)["proc_application_ms"], 100)
        self.assertEqual(guest_events(trace(True), "70")["events"], 6)
        for log, pid in [(trace().splitlines()[0]+"\n"+trace(), None), (trace(True), "71"), (trace(), "70"), (trace(True), None),
                         (trace().replace("10.200000", "10.000001"), None),
                         (trace().replace("70 70", "70 71", 1), None),
                         (trace().replace("resume", "pause"), None)]:
            with self.assertRaises(ValueError):
                guest_events(log, pid)

    def test_timeline_rejects_out_of_order_events_and_wrong_origin(self):
        marks = dict.fromkeys(("session.prepare", "managed.spawn", "launch.prepare", "shell.spawn",
                               "home.authorized", "home.spawn", "zygote.boot_completed",
                               "activity.authorized", "activity.spawn", "activity.application.observed",
                               "activity.create.observed", "activity.resume.observed",
                               "activity.destroy.observed", "session.stop.requested",
                               "session.readiness.withdrawn"), 1000000)
        row = dict(run="id", mode="test", ok=1, request_spawn_ms=1, request_application_ms=1)
        self.assertEqual(sum(r["interval_ms"] for r in timeline(row, marks)), 1)
        with self.assertRaises(ValueError):
            list(timeline(dict(row, request_application_ms=2), marks))
        marks["managed.spawn"] += 1
        with self.assertRaises(ValueError):
            list(timeline(row, marks))

    def test_excludes_bad_clocks_builds_and_failures_without_merging_modes(self):
        rows = [dict(mode="cold", ok=1, cost_ms=n) for n in range(1, 11)]
        for bad in (dict(ok=0), dict(clock_gap=1), dict(rebuilt=1)):
            rows.append(dict(rows[0], **bad) | {"cost_ms": 200})
        rows.append(dict(mode="warm", ok=1, cost_ms=1))
        cold, warm = summary(rows)
        self.assertEqual((cold["n"], cold["attempts"], cold["failed"]), (10, 13, 1))
        self.assertEqual((cold["median"], cold["mad"], cold["p90"], cold["p95"]), (5.5, 2.5, 9, 10))
        self.assertEqual(warm["n"], 1)


if __name__ == "__main__":
    unittest.main()
