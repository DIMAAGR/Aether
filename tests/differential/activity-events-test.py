"""Parser controls only. These records never count as an Android run."""
from pathlib import Path
import runpy
import unittest
from concurrent.futures import Future
from tempfile import TemporaryDirectory
from unittest.mock import Mock

HERE = Path(__file__).resolve().parent
domain = runpy.run_path(str(HERE / "binder-domain.py"))
events = domain["activity_events"]
expected = (HERE.parent / "fixtures/activity-probe/events.expected").read_text().splitlines()


class ActivityEvents(unittest.TestCase):
    def test_pid_and_tag_are_required(self):
        line = "12-15 00:00:00.000 12345     1 I AetherActivityProbe: resume\n"
        self.assertEqual(events(line, 12345), ["resume"])
        self.assertEqual(events(line, 2345), [])
        self.assertEqual(events(line.replace("Probe", "ProbeOther"), 12345), [])
        self.assertEqual(events("ActivityManager accepted dev.aether.activityprobe/.ProbeActivity", 12345), [])

    def test_supervisor_requires_an_admitted_pid_and_all_events(self):
        with TemporaryDirectory() as path:
            logs = Path(path)
            server = Mock()
            server.poll.return_value = None
            started = Future()
            managed = logs / "managed.stderr"
            managed.write_text("Force stopping dev.aether.activityprobe appid=10009 user=0: start failure")
            with self.assertRaisesRegex(RuntimeError, "rejected"):
                domain["require_activity"](logs, server, started)
            managed.write_text("")
            app = Mock(pid=12345, returncode=1)
            app.poll.return_value = 1
            started.set_result(app)
            output = logs / "activity-probe.stderr"
            lines = [f"12-15 00:00:00.000 12345 12345 I AetherActivityProbe: {s}\n" for s in expected]
            for records in [lines[:-1], lines + lines[-1:], lines[::-1]]:
                output.write_text("".join(records))
                with self.assertRaises(RuntimeError):
                    domain["require_activity"](logs, server, started)
                self.assertFalse((logs / "activity-events.txt").exists())
            output.write_text("".join(lines))
            domain["require_activity"](logs, server, started)
            self.assertEqual((logs / "activity-events.txt").read_text().splitlines(), expected)

    def test_no_reordering_deduplication_or_completion(self):
        lines = [f"12-15 00:00:00.000 12345 12345 I AetherActivityProbe: {s}\n" for s in expected]
        self.assertEqual(events("".join(lines), 12345), expected)
        for invalid in (lines[:-1], lines + lines[-1:], reversed(lines)):
            self.assertNotEqual(events("".join(invalid), 12345), expected)


if __name__ == "__main__":
    unittest.main()
