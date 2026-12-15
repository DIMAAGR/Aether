"""Report host process lifetimes from a single session-companions trace."""
import json
from pathlib import Path


def counters(start, end):
    key = start["pid"]
    if end["pid"] != key:
        raise ValueError("process changed")
    row = {}
    if "start_ticks" in start and "start_ticks" in end:
        if any(start[k] != end[k] for k in ("start_ticks", "timebase")):
            raise ValueError(f"process or timebase changed {key}")
        num, den = end["timebase"]
        delta = {k: end[k] - start[k] for k in
                 ("user_ticks", "system_ticks", "idle_wakeups", "interrupt_wakeups", "pageins")}
        if min(delta.values()) < 0:
            raise ValueError(f"counter decreased {key}")
        row["cpu_ns"] = (delta.pop("user_ticks") + delta.pop("system_ticks")) * num // den
        row.update(delta, footprint_bytes=end["footprint_bytes"], resident_bytes=end["resident_bytes"])
    else:
        row["counters"] = "unavailable"
    return row


def timeline(lines):
    """Project a launch onto the supervisor clock, without mixing process counters."""
    samples = [json.loads(line) for line in lines]
    requests = [s["monotonic_ns"] for s in samples if s["event"] == "launch.prepare"]
    if len(requests) != 1:
        raise ValueError("expected a single launch request")
    for sample in sorted(samples, key=lambda item: item["monotonic_ns"]):
        if not sample["event"].startswith("worker."):
            yield dict(event=sample["event"], pid=sample.get("pid"),
                       from_launch_ns=sample["monotonic_ns"] - requests[0])


def activity_intervals(lines):
    """Show only observed intervals, even if the process later crashes."""
    previous = None
    for line in lines:
        sample = json.loads(line)
        name = sample["event"]
        if name == "activity.spawn":
            if previous is not None:
                raise ValueError("duplicate application process")
        elif name.startswith("activity.") and name.endswith(".observed"):
            if previous is None:
                raise ValueError("missing application process")
            duration = sample["monotonic_ns"] - previous["monotonic_ns"]
            if duration < 0:
                raise ValueError("unordered callbacks")
            yield dict(pid=sample["pid"], start=previous["event"], end=name,
                       observed_ns=duration, **counters(previous, sample))
        else:
            continue
        previous = sample


def report(lines):
    active = {}
    for line in lines:
        sample = json.loads(line)
        event = sample["event"]
        if not event.startswith("worker."):
            continue
        name, phase = event[7:].split(".", 1)
        key = (name, sample["pid"])
        if phase == "started":
            if key in active:
                raise ValueError(f"duplicate start {key}")
            active[key] = [sample]
        elif phase == "before_cleanup":
            active[key].append(sample)
        elif phase in ("kill_requested.reaped", "already_exited.reaped"):
            start, end = active.pop(key)
            if not start["monotonic_ns"] <= end["monotonic_ns"] <= sample["monotonic_ns"]:
                raise ValueError(f"unordered events {key}")
            row = dict(worker=name, pid=key[1], cleanup=phase.split(".")[0],
                       status=sample.get("returncode"),
                       observed_ns=end["monotonic_ns"] - start["monotonic_ns"],
                       cleanup_ns=sample["monotonic_ns"] - end["monotonic_ns"])
            row.update(counters(start, end))
            yield row
        else:
            raise ValueError(event)
    if active:
        raise ValueError(f"missing cleanup {list(active)}")


if __name__ == "__main__":
    import argparse
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trace", type=Path)
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--timeline", action="store_const", const=timeline, dest="summarize")
    modes.add_argument("--activity", action="store_const", const=activity_intervals, dest="summarize")
    args = parser.parse_args()
    with args.trace.open() as stream:
        summarize = args.summarize or report
        for worker in list(summarize(stream)):
            print(json.dumps(worker))
