"""Times of the stages of Aether sessions, and the difference of two runs.

    python3 -I tools/profile/stages.py SESSION...
    python3 -I tools/profile/stages.py --before SESSION... --after SESSION...

SESSION is a directory of target/differential of an opening with `-l`. With
several on one side, each number is the median of the sessions. `--json` gives
the schema `aether-stages/1`, which other tools may read. Records hold only
names from the source of Aether and numbers.
"""

import argparse
import json
import os
import statistics
import sys

VERSION = 1
SCHEMA = "aether-stages/1"
FIELDS = ("calls", "bytes", "inclusive_ns", "exclusive_ns", "cpu_ns", "wait_ns")


def records(session):
    """Every record of a session, with the log of the process as its role."""
    found = []
    for name in sorted(os.listdir(session)):
        if name != "stages.jsonl" and not name.endswith(".stderr"):
            continue
        role = "core" if name == "stages.jsonl" else name.removesuffix(".stderr")
        with open(os.path.join(session, name), errors="replace") as lines:
            for line in lines:
                if not line.startswith('{"v":'):
                    continue
                try:
                    record = json.loads(line)
                except ValueError:
                    continue  # The process ended while it wrote.
                if record["v"] != VERSION:
                    raise SystemExit(f"{session}: format {record['v']} is unknown")
                found.append(record | {"role": role})
    return found


def summary(session):
    """What each stage of each process cost. A child is taken from its parent."""
    found = [r for r in records(session) if r["stage"] != "clock.realtime"]
    if not found:
        raise SystemExit(f"{session}: no stages. Was it opened with -l?")
    children = {}
    for record in found:
        key = (record["pid"], record["parent"])
        children[key] = children.get(key, 0) + record["wall_ns"]
    stages = {}
    for record in found:
        row = stages.setdefault(
            (record["role"], record["stage"]), dict.fromkeys(FIELDS, 0) | {"each_ns": []}
        )
        wall = record["wall_ns"]
        row["calls"] += 1
        row["bytes"] += record["bytes"]
        row["inclusive_ns"] += wall
        row["exclusive_ns"] += max(0, wall - children.get((record["pid"], record["id"]), 0))
        row["cpu_ns"] += record["cpu_ns"]
        row["wait_ns"] += max(0, wall - record["cpu_ns"])
        row["each_ns"].append(wall)
    start = min(r["start_ns"] for r in found)
    end = max(r["start_ns"] + r["wall_ns"] for r in found)
    return {"span_ns": end - start, "records": len(found), "stages": stages}


def median_of(sessions):
    """One summary for many sessions. A stage that one lacks counts as zero."""
    parts = [summary(session) for session in sessions]
    names = dict.fromkeys(name for part in parts for name in part["stages"])
    stages = {}
    for name in names:
        rows = [part["stages"].get(name) for part in parts]
        row = {f: statistics.median([r[f] if r else 0 for r in rows]) for f in FIELDS}
        each = [ns for r in rows if r for ns in r["each_ns"]]
        row |= {"median_ns": statistics.median(each), "min_ns": min(each), "max_ns": max(each)}
        stages[name] = row
    return {
        "sessions": len(parts),
        "span_ns": statistics.median([p["span_ns"] for p in parts]),
        "spans_ns": [p["span_ns"] for p in parts],
        "records": statistics.median([p["records"] for p in parts]),
        "stages": stages,
    }


def as_json(side):
    rows = [{"process": p, "stage": s} | row for (p, s), row in side["stages"].items()]
    return side | {"stages": rows}


def ms(ns):
    return f"{ns / 1e6:.1f}"


def show(side, least):
    print(f"sessions={side['sessions']} span={ms(side['span_ns'])} ms records={side['records']:.0f}")
    print(f"{'process':20} {'stage':28} {'calls':>5} {'MB':>7} {'incl':>8} {'excl':>8} {'each':>8} {'cpu':>8} {'wait':>8}")
    for (process, stage), row in side["stages"].items():
        if 0 < row["inclusive_ns"] < least * 1e6:
            continue
        values = (row["inclusive_ns"], row["exclusive_ns"], row["median_ns"], row["cpu_ns"], row["wait_ns"])
        cells = " ".join(f"{ms(v):>8}" for v in values)
        print(f"{process:20} {stage:28} {row['calls']:5.0f} {row['bytes'] / 1e6:7.1f} {cells}")


def compare(before, after, least):
    print(f"span {ms(before['span_ns'])} -> {ms(after['span_ns'])} ms, sessions {before['sessions']} and {after['sessions']}")
    print(f"{'process':20} {'stage':28} {'before':>8} {'after':>8} {'change':>8}  calls (exclusive ms)")
    empty = dict.fromkeys(FIELDS, 0)
    rows = []
    for name in dict.fromkeys([*before["stages"], *after["stages"]]):
        a = before["stages"].get(name, empty)
        b = after["stages"].get(name, empty)
        rows.append((b["exclusive_ns"] - a["exclusive_ns"], name, a, b))
    for change, (process, stage), a, b in sorted(rows, key=lambda row: row[0]):
        if abs(change) < least * 1e6 and a["calls"] == b["calls"]:
            continue
        print(
            f"{process:20} {stage:28} {ms(a['exclusive_ns']):>8} {ms(b['exclusive_ns']):>8} "
            f"{change / 1e6:+8.1f}  {a['calls']:.0f} -> {b['calls']:.0f}"
        )


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    parser.add_argument("sessions", nargs="*")
    parser.add_argument("--before", nargs="+")
    parser.add_argument("--after", nargs="+")
    parser.add_argument("--least", type=float, default=2, help="hide stages below this many ms")
    parser.add_argument("--json", action="store_true")
    options = parser.parse_args()
    if options.before and options.after and not options.sessions:
        before, after = median_of(options.before), median_of(options.after)
        if options.json:
            json.dump({"schema": SCHEMA, "before": as_json(before), "after": as_json(after)}, sys.stdout, indent=1)
        else:
            compare(before, after, options.least)
    elif options.sessions and not options.before and not options.after:
        side = median_of(options.sessions)
        if options.json:
            json.dump({"schema": SCHEMA, "run": as_json(side)}, sys.stdout, indent=1)
        else:
            show(side, options.least)
    else:
        parser.error("give SESSION..., or both --before and --after")


if __name__ == "__main__":
    main()
