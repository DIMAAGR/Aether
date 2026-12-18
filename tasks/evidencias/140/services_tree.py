"""SystemServerTiming as a tree, per session, and medians across sessions.

Reads managed.stderr of each session directory given. Pairs each
`D SystemServerTiming: X` with the next `V SystemServerTiming: X took to
complete: N ms` on the SystemServer main thread (pid == tid), nesting by order.
Durations are inclusive: never add a parent and its children. Prints, for the
children of the three start phases, the median and range in ms and how many
sessions had the step. Reading evidence only, no measurement of its own.
usage: python3 -I services_tree.py <session-dir>... [--json out.jsonl]
"""
import json
import re
import statistics
import sys
from pathlib import Path

LINE = re.compile(r"^\S+ \S+\s+(\d+)\s+(\d+) ([DV]) SystemServerTiming: (.+?)(?: took to complete: (\d+)ms)?$")
PHASES = ("startBootstrapServices", "startCoreServices", "startOtherServices", "InitBeforeStartServices", "StartServices")


def tree(path):
    stack, rows = [], []
    for raw in path.read_text(errors="replace").splitlines():
        m = LINE.match(raw)
        if not m or m.group(1) != m.group(2):
            continue
        kind, name, ms = m.group(3), m.group(4), m.group(5)
        if kind == "D":
            stack.append(name)
        elif ms is not None and name in stack:
            # A step opened inside this one and never closed (a log line
            # lost or a step that does not report) must not hide its parent.
            while stack.pop() != name:
                pass
            rows.append((stack[-1] if stack else "", name, int(ms)))
    return rows


def main(args):
    out = None
    if "--json" in args:
        i = args.index("--json")
        out, args = Path(args[i + 1]), args[:i] + args[i + 2:]
    per = {}
    sessions = 0
    records = []
    for d in args:
        f = Path(d) / "managed.stderr"
        if not f.is_file():
            continue
        rows = tree(f)
        if not rows:
            continue
        sessions += 1
        for parent, name, ms in rows:
            if parent in PHASES or name in PHASES:
                per.setdefault((parent, name), []).append(ms)
            records.append({"session": Path(d).name, "parent": parent, "step": name, "ms": ms})
    print(f"sessions={sessions}")
    ranked = sorted(per.items(), key=lambda kv: -statistics.median(kv[1]))
    for (parent, name), values in ranked:
        if statistics.median(values) < 40:
            continue
        print(f"{statistics.median(values):7.0f}  {min(values):5d}-{max(values):<5d} n={len(values):<3d} {parent or '-'} > {name}")
    if out:
        with out.open("w") as f:
            for r in records:
                f.write(json.dumps(r) + "\n")


if __name__ == "__main__":
    main(sys.argv[1:])
