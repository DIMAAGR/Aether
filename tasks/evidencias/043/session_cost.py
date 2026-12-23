"""AET-043: what each process of a QuickCore session costs, stage by stage.

session_cost.py <audit aether> <apk> <output directory> [--rest SECONDS] [--reopen N] [--storage DIRECTORY]
The first round installs the app in a disposable HOME and opens it, the others reopen it. A script scrolls and
clicks, waits, and closes. Every 0.2 s proc_pid_rusage of each process of the session gives CPU, wakeups, disk
and physical footprint. A stage is what was added between its first and last sample, so a process that ends loses
at most 0.2 s. Pages that several processes map count in each one that touched them. Nobody may use the Mac.
"""
import argparse
import ctypes
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import time

here = Path(__file__).resolve()
sys.path[:0] = [str(here.parents[1] / "172"), str(here.parents[1] / "168")]
from idle import window
from steady_state import RusageV2

LIBPROC = ctypes.CDLL("/usr/lib/libproc.dylib")
parser = argparse.ArgumentParser()
parser.add_argument("cli", type=Path)
parser.add_argument("apk", type=Path)
parser.add_argument("out", type=Path)
parser.add_argument("--rest", type=int, default=60)
parser.add_argument("--reopen", type=int, default=2)
parser.add_argument("--storage", type=Path)
args = parser.parse_args()
args.out.mkdir(parents=True, exist_ok=True)


class Timebase(ctypes.Structure):
    _fields_ = [("numer", ctypes.c_uint32), ("denom", ctypes.c_uint32)]


base = Timebase()
ctypes.CDLL(None).mach_timebase_info(ctypes.byref(base))
FIELDS = ("cpu_ms", "idle_wakeups", "interrupts", "read_kib", "written_kib")


def usage(pid):
    r = RusageV2()
    if LIBPROC.proc_pid_rusage(pid, 2, ctypes.byref(r)):
        return None
    cpu = (r.user_time + r.system_time) * base.numer / base.denom / 1e6
    return [cpu, r.pkg_idle_wkups, r.interrupt_wkups, r.diskio_bytesread / 1024, r.diskio_byteswritten / 1024], r.phys_footprint / 2**20


def family(root):
    rows = [r.split(None, 2) for r in subprocess.run(["ps", "-axo", "pid=,ppid=,command="], capture_output=True, text=True).stdout.splitlines()]
    found = {root}
    for _ in range(6):
        found |= {int(r[0]) for r in rows if int(r[1]) in found}
    return {int(r[0]): role(r[2]) for r in rows if int(r[0]) in found and len(r) == 3 and not r[2].startswith("ps ")}


def role(command):
    for word, name in (("dex-high-heap", "app"), ("binder-service-manager", "servicemanager"), ("graphics-allocator", "allocator"),
                       ("aether-window", "window"), ("AETHER_APP_SCRIPT", "window"), ("installd", "installd"), ("check-policy", "policy"), ("angle_display", "gpu"), (" vold ", "vold"), ("audio", "audio")):
        if word in command:
            return name
    if " run " in command:
        return "cli"
    if "activity-" in command.split("/")[-1]:
        return "window"
    return command.split("/")[-1].split()[0][:24]


pause = 9999
waits = args.rest * 1000 // pause
SCRIPT = ["wait 3000", "wheel 540 1500 -900", "wait 700", "wheel 540 1500 900", "wait 700", "tap 540 1200", "wait 500", "tap 540 1200",
          "wait 500", "tap 540 1200", "wait 1500", *[f"wait {pause}"] * waits, f"wait {max(args.rest * 1000 % pause, 1)}", "wait 100", "close"]
RESTING = 11  # the first wait that only rests


def session(env, app, name):
    log = args.out / f"{name}.log"
    start = time.monotonic()
    with open(log, "w") as file:
        child = subprocess.Popen([args.cli, "run", app, "--regime", "quickcore", "-l", "--hold", str(args.rest + 40)], env=env, stdin=subprocess.DEVNULL,
                                 stdout=file, stderr=subprocess.STDOUT)
    samples, roles, stage, preview = [], {}, "opening", None
    marks = {"opening": 0.0}
    while child.poll() is None:
        roles |= family(child.pid)
        samples.append((time.monotonic() - start, stage, {pid: value for pid in roles if (value := usage(pid))}))
        if preview is None and (found := re.search(r"activity-[0-9a-f]{32}", log.read_text(errors="replace"))):
            preview = Path("target/differential") / found[0] / "preview.stdout"
        if preview and preview.exists():
            text = preview.read_text(errors="replace")
            steps = [int(n) for n in re.findall(r"script step=(\d+)", text)]
            new = ("closing" if "close sent" in text else "rest" if steps and max(steps) >= RESTING else "gestures" if steps else
                   "first image" if "presented=1 " in text else stage)
            if new != stage:
                stage = new
                marks[stage] = time.monotonic() - start
        time.sleep(0.2)
    marks["end"] = time.monotonic() - start
    left = [pid for pid, name in roles.items() if usage(pid) and pid in family(pid)]
    spent, last = {}, {}
    for _, stage, values in samples:
        for pid, (value, footprint) in values.items():
            row = spent.setdefault(stage, {}).setdefault(roles[pid], [0.0] * len(FIELDS) + [0.0])
            for i, now in enumerate(value):
                row[i] += now - last.get(pid, [0] * len(FIELDS))[i]
            row[-1] = max(row[-1], footprint)
            last[pid] = value
    result = dict(name=name, exit=child.returncode, left=len(left), marks={k: round(v, 2) for k, v in marks.items()},
                  stages={s: {r: dict(zip((*FIELDS, "footprint_mib"), (round(x, 1) for x in row))) for r, row in rows.items()} for s, rows in spent.items()})
    print(json.dumps(result), flush=True)
    return result


with tempfile.TemporaryDirectory(prefix="aether-cost-") as tmp:
    home = Path(tmp).resolve()
    env = {k: v for k, v in os.environ.items() if not k.startswith("AETHER_")} | {"HOME": str(home), "AETHER_AUDIT_OWN_VOLUME": "1"}
    env.setdefault("ANDROID_HOME", str(Path.home() / "Library/Android/sdk"))
    begin = time.monotonic()
    subprocess.run([args.cli, "install", "--yes", args.apk], env=env, check=True, capture_output=True)
    print(f"install {time.monotonic() - begin:.2f} s", flush=True)
    app, = (home / "Library/Application Support/Aether/Applications").glob("*.aet")
    if args.storage:
        shared = home / "Library/Application Support/Aether/Storage"
        shared.mkdir(mode=0o700)
        shutil.copytree(args.storage, shared / "0")
    script = args.out / "cost.script"
    script.write_text("\n".join(SCRIPT) + "\n")
    env["AETHER_APP_SCRIPT"] = str(script.resolve())
    results = []
    for turn in range(args.reopen + 1):
        with window(20, 1800):
            results.append(session(env, app, "first" if turn == 0 else f"again-{turn}"))
for result in results:
    marks = list(result["marks"].items())
    print(f"\n== {result['name']} exit={result['exit']} processes left={result['left']}")
    for (stage, at), (_, until) in zip(marks, marks[1:]):
        rows = result["stages"].get(stage, {})
        print(f"{stage}: {until - at:.1f} s")
        for name, row in sorted(rows.items(), key=lambda r: -r[1]["cpu_ms"]):
            print("   " + f"{name:18}" + " ".join(f"{k}={row[k]:g}" for k in (*FIELDS, "footprint_mib")))
sys.exit(any(r["exit"] or r["left"] for r in results))
