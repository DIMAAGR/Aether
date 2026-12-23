"""AET-137 S8: click to screen of the Counter in one regime, spaced and immediate clicks in alternating sessions.

quickcore_clicks.py [aether with counter-audit] [sessions per kind] [clicks] [regime]
Every session must pass counter_clicks.replay: 0 to N in order, one window, a positive receipt per number.
The queue is from the finger going up to the arrival of the frame with the new number, the display from its
submission to the time on screen. Only the presenter's clock is used. Uses a disposable HOME.
A session that loses the focus to another app before its first click measured nothing: it is printed and repeated,
at most twice in the whole run. So is a session with a compiler running beside it. Any other failure ends the run.
The load and the busiest programs before and after each session are printed, never used to drop it.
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
sys.path[:0] = [str(root / p) for p in ("tests/differential", "tests/support", "tasks/evidencias/172", "tasks/evidencias/135")]
import builds
import container_campaign as campaign
import suite_store
import counter_clicks
from compat_sources import checked
from idle import window

cli = Path(sys.argv[1]).resolve() if sys.argv[1:] else campaign.CLI
sessions = int(sys.argv[2]) if sys.argv[2:] else 3
clicks = int(sys.argv[3]) if sys.argv[3:] else 20
regime = sys.argv[4] if sys.argv[4:] else "quickcore"
# "rest" is a person who looks at the screen before the next click: fewer clicks, to fit the session.
KINDS = {"spaced": ("300,700", clicks), "immediate": ("0,0", clicks), "rest": ("2000,2000", min(clicks, 8))}
FATAL = re.compile(r"SIGABRT|Fatal signal|FATAL EXCEPTION|JNI DETECTED ERROR")
lost = []
out = root / "target/differential/suites/aet-137" / f"{time.strftime('%Y%m%d-%H%M%S')}-{regime}-clicks"
suite_store.rotate(out)
out.parent.mkdir(parents=True, exist_ok=True)


def session(user, kind, turn):
    gap, clicks = KINDS[kind]
    log = out / f"{kind}-{turn}.log"
    with open(log, "w") as file:
        code = subprocess.run(
            [cli, "run", campaign.COUNTER_NAME, "--regime", regime, "-l", "--hold", "25"], cwd=root,
            env=user.env | {"AETHER_COUNTER_CLICKS": "1", "AETHER_COUNTER_TARGET": str(clicks),
                            "AETHER_COUNTER_GAP_MS": gap},
            stdin=subprocess.DEVNULL, stdout=file, stderr=subprocess.STDOUT, timeout=240).returncode
    text = log.read_text(errors="replace")
    logs = root / "target/differential" / re.findall(r"activity-[0-9a-f]{32}", text)[-1]
    trace = (logs / "preview.stdout").read_text()
    if code and "counter failure=focus" in trace and "counter value=1 " not in trace and len(lost) < 2:
        lost.append(logs.name)
        print(kind, turn, f"repeated: focus lost before the first click, evidence={logs.name}", flush=True)
        return session(user, kind, turn)
    checked(code == 0, f"{kind}: exit {code} {trace[-300:]}")
    checked(not any(FATAL.search(p.read_text(errors="replace")) for p in logs.glob("*.stderr")), f"{kind}: fatal line")
    seen = counter_clicks.replay(logs, trace, counter_clicks.calibration(trace)["target"])
    checked(len(seen["clicks"]) == clicks, f"{kind}: {len(seen['clicks'])} clicks")
    rows = []
    for click in seen["clicks"]:
        up, frame = click["up"]["received_ns"], click["frame"]
        rows.append({"total": click["down_to_present_ns"] / 1e6, "up_total": click["up_to_present_ns"] / 1e6,
                     "queue": (frame["received_ns"] - up) / 1e6, "submit": (frame["submit_ns"] - frame["received_ns"]) / 1e6,
                     "display": (frame["presented_ns"] - frame["submit_ns"]) / 1e6})
    print(kind, turn, f"clicks={len(rows)} evidence={logs.name}", flush=True)
    return rows


def busy():
    lines = subprocess.run(["ps", "-Aro", "pcpu=,comm="], capture_output=True, text=True, check=True).stdout.splitlines()
    top = [(line.split(None, 1)[0], Path(line.split(None, 1)[1]).name) for line in lines[:3]]
    return f"load={os.getloadavg()[0]:.1f} " + " ".join(f"{name}:{share}" for share, name in top)


def at(values, share):
    return sorted(values)[math.ceil(share * len(values)) - 1]


taken = {kind: [] for kind in KINDS}
with campaign.home(out) as user, window(20, 900), builds.watch(out / "builds.txt") as compilers:
    user("install", "--yes", campaign.COUNTER)
    for turn in range(sessions):
        for kind in KINDS if turn % 2 == 0 else reversed(KINDS):
            while True:
                start = compilers.quiet()
                before = busy()
                rows = session(user, kind, turn)
                values = [r["total"] for r in rows]
                print(f"  median={statistics.median(values):.1f} first={values[0]:.1f} max={max(values):.1f} ms · "
                      f"before {before} · after {busy()}", flush=True)
                if not compilers.beside(start):
                    break
                print(kind, turn, "repeated: a compiler ran beside it", flush=True)
            taken[kind] += rows
(out / "clicks.json").write_text(json.dumps(taken))
for kind, rows in taken.items():
    for part in rows[0]:
        values = [r[part] for r in rows]
        print(f"{kind:10} {part:9} n={len(values)} median={statistics.median(values):.1f} p95={at(values, .95):.1f} "
              f"p99={at(values, .99):.1f} max={max(values):.1f} ms")
print("approved", out)
