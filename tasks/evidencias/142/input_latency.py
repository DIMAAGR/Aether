"""AET-142 S3: event to screen for typing, scrolling, dragging, focus and window size, in QuickCore.

input_latency.py <audit aether> [sessions]
The window script sends each event through AppKit to the Input and Layout probes, installed in a disposable HOME. The
presenter stamps the event and every frame shown. The authority stamps the frame the app queued for it. Both read the
clocks of this Mac, whose distance is measured here, before and after each session.
A response is the first frame queued after the event, so a frame already on its way counts for the next event only.
The caret of the text field blinks each 500 ms and may answer in place of a key: the first key of a burst is the
fairest number. Nobody may use the Mac.
"""
import json
import math
import os
from pathlib import Path
import re
import statistics
import subprocess
import sys
import time

root = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(root / p) for p in ("tests/differential", "tests/support", "tasks/evidencias/172")]
import container_campaign as campaign
import suite_store
from compat_sources import checked
from idle import window

cli = Path(sys.argv[1]).resolve()
sessions = int(sys.argv[2]) if sys.argv[2:] else 3
PROBES = root / "essentials/probes/visual/ref-m05-close4"
letters = [step for c in "abcdefghijkl" for step in (f"type {c}", "wait 230")]
accents = [step for c in "áéíóúâêôãõàç" for step in (f"type {c}", "wait 230")]
CASES = {
    "input": ["wait 2500", "tap 540 1290", "wait 1300", *letters, "wait 600"],
    "accents": ["wait 2500", "tap 540 1290", "wait 1300", *accents, "wait 600"],
    "layout": ["wait 2500", *["wheel 540 1500 -300", "wait 900", "wheel 540 1500 300", "wait 900"] * 3,
               "press 540 1700", "wait 200", "move 540 900", "wait 200", "move 540 1700", "wait 200", "release", "wait 900",
               *[step for h in (2000, 1500, 1100, 1900, 2390) for step in (f"stretch 1080 {h}", "wait 900")]],
}
FATAL = re.compile(r"SIGABRT|Fatal signal|FATAL EXCEPTION|JNI DETECTED ERROR")
out = root / "target/differential/suites/aet142" / f"{time.strftime('%Y%m%d-%H%M%S')}-latency"
suite_store.rotate(out)
out.parent.mkdir(parents=True, exist_ok=True)


def offset():
    """CLOCK_MONOTONIC minus Mach uptime, in seconds, from the closest of 50 pairs."""
    best = None
    for _ in range(50):
        a = time.clock_gettime_ns(time.CLOCK_UPTIME_RAW)
        b = time.clock_gettime_ns(time.CLOCK_MONOTONIC)
        c = time.clock_gettime_ns(time.CLOCK_UPTIME_RAW)
        if best is None or c - a < best[0]:
            best = c - a, b - (a + c) // 2
    return best[1] / 1e9


def session(user, app, turn):
    """One case in one session. The accents go to the text field of Input too, as an accent and its letter."""
    probe = "input" if app == "accents" else app
    script = out / f"{app}.script"
    script.write_text("\n".join([*CASES[app], "close"]) + "\n")
    before = offset()
    done = subprocess.run([cli, "run", f"dev.aether.probes.{probe}", "--regime", "quickcore", "-l", "--hold", "60"], cwd=root,
                          env=user.env | {"AETHER_APP_SCRIPT": str(script)}, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=200)
    after = offset()
    text = done.stdout + done.stderr
    logs = root / "target/differential" / re.findall(r"activity-[0-9a-f]{32}", text)[0]
    trace = (logs / "preview.stdout").read_text()
    checked(done.returncode == 0, f"{app}: exit {done.returncode} {trace[-300:]}")
    checked(not any(FATAL.search(p.read_text(errors="replace")) for p in logs.glob("*.stderr")), f"{app}: fatal line")
    checked(abs(after - before) < 5e-4, f"the clocks drifted {after - before}")
    # A new size restarts the numbers of the app, and the window redraws by itself under numbers no app queued. A
    # frame shown is the last one queued before it with its number.
    queued = [(int(n), int(ns) / 1e9 - before) for n, ns in re.findall(r"timing queued layer=\d+ frame=(\d+) ns=(\d+)", text)]
    shown = []
    for n, t in re.findall(r"^presented=(\d+) time=([\d.]+)", trace, re.M):
        mine = [q for number, q in queued if number == int(n) and q < float(t)]
        if mine:
            shown.append((max(mine), float(t)))
    checked(len(shown) > 10, f"{app}: {len(shown)} frames shown, {len(queued)} queued")
    rows, last = [], {}
    for line in trace.splitlines():
        if line == "window focus acquired":
            continue
        found = re.match(r"input=(\w+) time=([\d.]+)", line)
        if not found:
            continue
        kind, at = "accent" if app == "accents" and found[1] == "key" else found[1], float(found[2])
        first = at - last.get(kind, 0) > .15
        last[kind] = at
        answer = min((frame for frame in shown if frame[0] > at), default=None)
        # With nothing to redraw the app stays quiet: a drag inside the touch slop, for one.
        if answer is None or answer[0] - at > .4:
            rows.append({"kind": kind, "first": first, "answered": False})
            continue
        rows.append({"kind": kind, "first": first, "answered": True, "app": (answer[0] - at) * 1e3,
                     "screen": (answer[1] - answer[0]) * 1e3, "total": (answer[1] - at) * 1e3})
    print(app, turn, f"events={len(rows)} evidence={logs.name}", flush=True)
    return rows


def at(values, share):
    return sorted(values)[math.ceil(share * len(values)) - 1]


rows = []
with campaign.home(out) as user, window(10, 1800):
    for app in ("input", "layout"):
        user("install", "--yes", PROBES / f"{app}.apk")
    for turn in range(sessions):
        for app in CASES if turn % 2 == 0 else reversed(CASES):
            rows += session(user, app, turn)
(out / "events.json").write_text(json.dumps(rows))
for kind in dict.fromkeys(r["kind"] for r in rows):
    for first in (True, False):
        group = [r for r in rows if r["kind"] == kind and r["first"] == first]
        seen = [r for r in group if r["answered"]]
        if not seen:
            continue
        parts = " ".join(f"{part} median={statistics.median(r[part] for r in seen):.1f} p95={at([r[part] for r in seen], .95):.1f}"
                         for part in ("total", "app", "screen"))
        print(f"{kind:8} {'alone' if first else 'following':9} n={len(seen)}/{len(group)} {parts} max={max(r['total'] for r in seen):.1f} ms")
print("approved", out)
