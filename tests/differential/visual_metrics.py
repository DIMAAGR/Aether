"""Replay existing worker samples, preserving gaps and separating host receipts."""
import json
from pathlib import Path
import re
import sys


def session_path(summary, name):
    if not re.fullmatch("activity-[0-9a-f]{32}", name):
        raise ValueError("unexpected generation")
    archived = summary.parent / name
    if archived.is_dir() and not archived.is_symlink():
        return archived
    return Path(__file__).resolve().parents[2] / "target/differential" / name


def summarize(log):
    events = list(map(json.loads, (log / "activation.jsonl").read_text().splitlines()))
    live = {}
    samples = {}
    counts = dict(started=0, reaped=0, forced=0)
    for row in events:
        event, pid = row["event"], row.get("pid")
        if event.startswith("worker.") and event.endswith(".started"):
            if pid in live:
                raise ValueError("overlapping PID")
            live[pid] = event[:-len(".started")]
            counts["started"] += 1
        if event.endswith(".reaped") and event.startswith("worker."):
            if not event.startswith(live.pop(pid) + "."):
                raise ValueError("reaped a different worker")
            counts["reaped"] += 1
            counts["forced"] += int(".kill_requested." in event)
        if "start_ticks" in row:
            samples.setdefault((pid, row["start_ticks"]), []).append(row)
    counts["unmatched"] = len(live)
    sequence = [row["event"] for row in events if row["event"] in {
        "visual.preview.closed", "session.stop.requested", "session.readiness.withdrawn"}]
    counts["withdrawn"] = sequence == [
        "visual.preview.closed", "session.stop.requested", "session.readiness.withdrawn"
    ] and events[-1]["event"] == "session.readiness.withdrawn"
    counts["activity_pids"] = [row["pid"] for row in events if row["event"] == "worker.activity-probe.started"]
    counts["preview_exit"] = [row.get("returncode") for row in events
                              if row["event"].startswith("worker.preview.") and row["event"].endswith(".reaped")]
    cpu = 0
    wakes = 0
    footprint = 0
    threads = 0
    pairs = 0
    for rows in samples.values():
        footprint = max(footprint, *(s["footprint_bytes"] for s in rows))
        threads = max(threads, *(s.get("threads", 0) for s in rows))
        if len(rows) < 2:
            continue
        a, b = rows[0], rows[-1]
        pairs += 1
        n, d = a["timebase"]
        cpu += sum(b[key] - a[key] for key in ("user_ticks", "system_ticks")) * n / d
        wakes += b["idle_wakeups"] - a["idle_wakeups"]
    counts.update(sampled_workers=pairs, sampled_cpu_ms=round(cpu / 1e6, 2),
                  sampled_idle_wakeups=wakes, largest_worker_mib=round(footprint / 2**20, 2),
                  largest_worker_threads=threads)
    trace = (log / "preview.stdout").read_text()
    receipts = re.findall(r"^presented=(\d+) time=([.\d]+)$", trace, re.M)
    counts.update(presentations=len(receipts), drops=trace.count("drawable dropped"),
                  revoked=trace.endswith("revoked\n"))
    return counts


def verify_owner(metrics, trace, managed):
    windows = re.findall(r"^window=([1-9]\d*) source=APK ", trace, re.M)
    finished = re.findall(r"^visual: finish accepted pid=(\d+)$", managed, re.M)
    deliveries = re.findall(r"^visual: input finished pid=(\d+) ", managed, re.M)
    if (len(windows) != 1 or len(finished) != 1 or [int(finished[0])] != metrics["activity_pids"]
            or any(pid != finished[0] for pid in deliveries)):
        raise RuntimeError("ambiguous window, foreign input or missing Activity finish")
    return int(windows[0]), int(finished[0])


def require_cleanup(metrics):
    if (not metrics["started"] or metrics["started"] != metrics["reaped"]
            or metrics["forced"] or metrics["unmatched"] or not metrics["withdrawn"]
            or metrics["preview_exit"] != [0] or not metrics["revoked"]):
        raise RuntimeError("incomplete or forced visual shutdown")


if __name__ == "__main__":
    for arg in sys.argv[1:]:
        path = Path(arg)
        for f in sorted(path.rglob("summary.json")):
            row = json.loads(f.read_text())
            if "session" in row:
                print(json.dumps(dict(batch=path.name, app=row["name"], session=row["session"],
                                      exit=row["exit"], **summarize(session_path(f, row["session"])))))
