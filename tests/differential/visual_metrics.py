"""Replay existing worker samples, preserving gaps and separating host receipts."""
import json
from pathlib import Path
import re
import sys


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


if __name__ == "__main__":
    for arg in sys.argv[1:]:
        path = Path(arg)
        for f in sorted(path.rglob("summary.json")):
            row = json.loads(f.read_text())
            if "session" in row:
                print(json.dumps(dict(batch=path.name, app=row["name"], session=row["session"],
                                      exit=row["exit"], **summarize(path.parent / row["session"]))))
