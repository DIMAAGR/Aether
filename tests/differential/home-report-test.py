"""Guard the Android accounting and the independently validated hosted controls."""
import contextlib
import io
from pathlib import Path
import runpy
import unittest

HERE = Path(__file__).resolve().parent
REPORT = runpy.run_path(str(HERE / "home-report.py"))
EVIDENCE = HERE.parents[1] / "tasks/evidencias"
TRACE = """# entries-in-buffer/entries-written: 4/4
other-1 ( 1) 1.000001: sched_wakeup: comm=main pid=42 prio=100
other-1 ( 1) 1.000002: sched_switch: prev_comm=other prev_pid=1 x next_pid=42 x
dev.aether.home-42 ( 42) 1.000003: sched_wakeup: comm=other pid=1 prio=100
dev.aether.home-42 ( 42) 1.000009: sched_switch: prev_comm=main prev_pid=42 x next_pid=1 x
"""


class ReportTest(unittest.TestCase):
    def test_scheduler(self):
        with contextlib.redirect_stdout(io.StringIO()) as output:
            REPORT["android"](TRACE)
        self.assertIn("intervals=1 cpu_us=7 sched_wakeup=1", output.getvalue())

    def test_incomplete(self):
        for data in (TRACE.replace("4/4", "4/6"), TRACE.replace("next_pid=42", "next_pid=1"),
                     TRACE.replace("prev_pid=42", "prev_pid=1")):
            with self.assertRaises(ValueError):
                REPORT["android"](data)

    def test_supervision_first(self):
        with contextlib.redirect_stdout(io.StringIO()):
            REPORT["hosted"](EVIDENCE / "030-activation-badfa1ae.jsonl", "normal")
            REPORT["hosted"](EVIDENCE / "030-activation-297d785d.jsonl", "locked")
            with self.assertRaises(ValueError):
                REPORT["hosted"](EVIDENCE / "030-activation-f8f8cdff.jsonl", "locked")


if __name__ == "__main__":
    unittest.main()
