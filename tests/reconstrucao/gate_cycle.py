"""Fail closed on the dedicated Health owner cycle before bench_capture.emit.

One cold exercise_notifications invocation, with private streams only.
This checks visible edges. It cannot attest to physical cancellation.
"""
from pathlib import Path
import re

from . import bench_receipts
from .bench_receipts import require
from .bench_report import _uint


# Health::dispatch logs successful registrations and Health::release logs
# only the first death of 7. An error from forget may follow the final line.
CALLBACKS = b"".join(b"health: callback %d %s\n" % pair for pair in (
    (7, b"registered"), (8, b"registered"), (7, b"died"),
    (8, b"died"), (9, b"registered"), (9, b"unregistered"),
))
INSTANCE = re.compile(rb'"monotonic_ns":([0-9]{1,20}),"pid":[0-9]{1,10},')


def check(run, journal, stderr, status):
    """Consume raw bytes and the corresponding BEN13 fields, never a filtered trace."""
    _callbacks(run, stderr, status)
    require(run.get("mode") in ("R", "D", "O3"), "unsupported observation")
    _journal(run, journal)


def _callbacks(run, stderr, status):
    require(type(status) is int and status == 0, "owner did not exit cleanly")
    require(isinstance(run, dict) and run.get("unit") == "uptime_ns", "wrong clock")
    for key in ("started", "ended", "lost", "events", "written", "pid", "completed"):
        _uint(run.get(key))
    require(0 < run["pid"] < 2**31 and run["started"] < run["ended"]
            and run["completed"] == 1 and run["lost"] == 0, "invalid owner window")
    require(isinstance(stderr, bytes) and stderr == CALLBACKS,
            "unexpected callback sequence or diagnostic")


def _journal(run, journal):
    mode = run["mode"]
    require(isinstance(journal, bytes) and len(journal) == run["written"] <= 7 * 384,
            "invalid journal size")
    bench_receipts.observed(mode, run["events"], run["written"], {})
    if mode in ("R", "D"):
        return
    require(run["events"] == 7, "missing cycle edges")
    if mode == "O1":
        return
    rows = journal.splitlines(keepends=True)
    require(len(rows) == run["events"], "missing cycle edges")
    fixture = (Path(__file__).parent / "fixtures/health.jsonl").read_bytes()
    previous = run["started"]
    for row, expected in zip(rows, fixture.splitlines(keepends=True), strict=True):
        # Only the owner and its timestamp vary. Do not reserialize JSON,
        # normalize whitespace, sort, or silently ignore an unrelated row.
        clock = INSTANCE.search(row)
        require(clock, "missing observation time")
        stamp = int(clock[1])
        require(previous <= stamp <= run["ended"], "observation outside owner order")
        previous = stamp
        target = b'"monotonic_ns":%d,"pid":%d,' % (stamp, run["pid"])
        canonical, replacements = INSTANCE.subn(target, expected)
        require(replacements == 1 and row == canonical,
                "cycle does not match owner trace")
