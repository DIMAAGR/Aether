"""Keep Darwin process intervals separate from Android scheduler observations."""
import argparse
import json
from pathlib import Path
import re
import runpy

HERE = Path(__file__).resolve().parent
activation = runpy.run_path(str(HERE / "activation-report.py"))
check = runpy.run_path(str(HERE / "activity-shutdown.py"))["check"]


def android(trace):
    # Group by Linux TGID in the kernel trace, including threads gone before ps.
    header = re.search(r"entries-in-buffer/entries-written: (\d+)/(\d+)", trace)
    if not header or header[1] != header[2]:
        raise ValueError("missing or wrapped scheduler trace")
    processes = set(re.findall(r"dev\.aether\.home-(\d+)\s+\(\s*\1\)", trace))
    if len(processes) != 1:
        raise ValueError("expected one HOME process")
    pid, = processes
    tids = set(re.findall(r"-(\d+)\s+\(\s*" + pid + r"\)", trace))
    active = {}
    cpu_us = wakes = intervals = 0
    for line in trace.splitlines():
        wake = re.search(r"sched_wakeup: .*? pid=(\d+) ", line)
        if wake and wake[1] in tids:
            wakes += 1
        switch = re.search(r"(\d+)\.(\d{6}): sched_switch: .*?prev_pid=(\d+) .*?next_pid=(\d+) ", line)
        if not switch:
            continue
        sec, micros, prev, nxt = switch.groups()
        now = int(sec) * 1_000_000 + int(micros)
        if prev in tids:
            if prev not in active or active[prev] > now:
                raise ValueError("unpaired switch out")
            cpu_us += now - active.pop(prev)
            intervals += 1
        if nxt in tids:
            if nxt in active:
                raise ValueError("duplicate switch in")
            active[nxt] = now
    if active or not intervals:
        raise ValueError("incomplete scheduler interval")
    print(f"android pid={pid} tids={len(tids)} intervals={intervals} cpu_us={cpu_us} sched_wakeup={wakes}")


def hosted(path, case):
    check(path, case, True)
    samples = [json.loads(line) for line in path.read_text().splitlines()]

    def one(name):
        sample, = [entry for entry in samples if entry["event"] == name]
        return sample

    for name in ("session.stop.requested", "session.readiness.withdrawn") + (
            ("activity.application.observed", "activity.destroy.observed")
            if case == "normal" else ("control.locked.observed",)):
        delta = one(name)["monotonic_ns"] - one("launch.prepare")["monotonic_ns"]
        print(name, "from_launch_ns", delta)
    pairs = [("managed.services.observed", "session.stop.requested"),
             ("authority.before_launch", "authority.before_stop")]
    if case == "normal":
        pairs.extend([("home.spawn", "home.before_stop"), ("allocator.ready", "allocator.before_stop")])
    for first, last in pairs:
        start, end = one(first), one(last)
        data = activation["counters"](start, end)
        if "cpu_ns" not in data or end["monotonic_ns"] <= start["monotonic_ns"]:
            raise ValueError("missing interval")
        print(first, last, data)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("case", choices=["android", "normal", "locked"])
    parser.add_argument("trace", type=Path)
    args = parser.parse_args()
    if args.case == "android":
        android(args.trace.read_text())
    else:
        hosted(args.trace, args.case)
