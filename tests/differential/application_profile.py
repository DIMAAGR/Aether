"""Partition Activity Probe main-thread log intervals independently of Mach CPU time."""
import json
from pathlib import Path
import re
import sys

from home_results import counter, write


def intervals(server, pid):
    markers = ("Heap() entering", "InitDefaultPublicLibraries for_preload=1",
               "Load /system/lib64/libaether_framework_binder.so ",
               "JavaBinder: Java code calling transact", "I AetherActivityProbe: application package=")
    times = {}
    calls = []
    for line in server.splitlines():
        match = re.match(rf"^(\S+) (\d+):(\d+):(\d+)\.(\d+) +{pid} +{pid} ", line)
        if not match:
            continue
        day, *stamp = match.groups()
        h, m, s, ms = map(int, stamp)
        now = ((h*60+m)*60+s)*1000+ms
        for marker in markers:
            if marker in line:
                times.setdefault(marker, (day, now))
        if markers[3] in line:
            calls.append(now)
        if markers[-1] in line:
            break
    if tuple(times) != markers or len({day for day, _ in times.values()}) != 1:
        raise ValueError("missing, reordered or cross-day application markers")
    stamps = [t for _, t in times.values()]
    if stamps != sorted(stamps) or calls != sorted(calls) or calls[-1] > stamps[-1]:
        raise ValueError("nonmonotonic application clock")
    return dict(heap_to_preload_ms=stamps[1]-stamps[0], preload_to_bridge_ms=stamps[2]-stamps[1],
                bridge_to_first_call_ms=stamps[3]-stamps[2], first_call_to_app_ms=stamps[4]-stamps[3],
                java_transacts=len(calls),
                largest_intercall_ms=max((b-a for a, b in zip(calls, calls[1:])), default=0))


def sample(row):
    directory = Path(row["directory"])
    events = [json.loads(line) for line in (directory/"activation.jsonl").read_text().splitlines()]
    start, end = [m for m in events if m["event"] in
                  ("worker.activity-probe.started", "activity.application.observed")]
    stats = counter(start, end)
    pid = start["pid"]
    log = (directory/"activity-probe.stderr").read_text(errors="replace")
    result = dict(run=directory.name[-8:], exit=row["exit"], early=row["early"], pid=pid,
                  wall_ms=round((end["monotonic_ns"]-start["monotonic_ns"])/1e6, 3),
                  cpu_ms=round(stats["cpu_ns"]/1e6, 3), pageins=stats["pageins"],
                  footprint_bytes=stats["footprint_bytes"], **intervals(log, pid))
    for key in ("disk_read", "disk_write", "mach_calls", "unix_calls", "switches"):
        result[key] = end[key]-start[key]
    return result


if __name__ == "__main__":
    rows = [sample(row) for ledger in sys.argv[2:]
            for row in map(json.loads, Path(ledger).read_text().splitlines())]
    if not rows or len({r["run"] for r in rows}) != len(rows):
        raise SystemExit("missing or repeated application sample")
    write(Path(sys.argv[1]), rows)
