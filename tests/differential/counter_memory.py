"""Darwin observer for one installed Counter. No profiler code in the runtime."""
import ctypes
import json
import os
from pathlib import Path
import re
import subprocess
import time

from graphics_profile import public_sample
from home_campaign import EVIDENCE, threads
from worker_inventory import group

ROOT = Path("target/differential").resolve()
HOST = ctypes.CDLL(None)
ROLES = {"managed", "installer", "activity-probe", "preview"}


def identity(pid, start):
    # Same RUSAGE_INFO_V2 layout as activation_event. Never follow a reused PID.
    data = (ctypes.c_uint64 * 20)()
    if not start or pid <= 0 or HOST.proc_pid_rusage(pid, 2, ctypes.byref(data)) or data[10] != start:
        return None
    return dict(zip(("user", "system", "idle_wakeups", "interrupt_wakeups", "pageins",
                     "wired", "resident", "footprint"), data[2:10], strict=True))


def born(events):
    live = {}
    for e in events:
        m = re.fullmatch(r"worker\.(.+)\.started", e["event"])
        if m and e.get("start_ticks"):
            live[e["pid"]] = (m[1], e["start_ticks"])
        if e["event"].endswith(".reaped"):
            live.pop(e["pid"], None)
    return live


def sample(live, slots, now):
    result = {}
    for pid, (role, start) in live.items():
        data = identity(pid, start)
        if data is None:
            continue
        if role in ROLES:
            data["threads"] = threads(pid, start, slots)
        if identity(pid, start) is not None:
            result[role] = dict(pid=pid, **data)
    return dict(ns=now, until_ns=time.monotonic_ns(), workers=result)


def summarize(rows, first_ns, finish_ns):
    """Keep per-process peaks and sampled, stable post-frame deltas separate."""
    output = {}
    for role in sorted({r for s in rows for r in s["workers"]}):
        lane = [(s["ns"], s["workers"][role]) for s in rows if role in s["workers"]]
        pid, = {w["pid"] for _, w in lane}
        result = dict(pid=pid, count=len(lane), peak_sampled={})
        for metric in ("resident", "wired", "footprint"):
            result["peak_sampled"][metric] = max(w[metric] for _, w in lane)
        steady = [(n, w) for n, w in lane if first_ns + 4_000_000_000 <= n < finish_ns]
        if len(steady) > 1:
            (a, x), (b, y) = steady[0], steady[-1]
            if b <= a or any(y[k] < x[k] for k in ("user", "system", "idle_wakeups")):
                raise ValueError("counter rollback")
            result["steady"] = dict(wall_ns=b-a, footprint=y["footprint"],
                                    idle_wakeups=y["idle_wakeups"]-x["idle_wakeups"],
                                    cpu_ticks=y["user"]+y["system"]-x["user"]-x["system"])
        output[role] = result
    return output


def evidence(command):
    # evidence-run preserves full stdout, stderr and exit status for each tool.
    mask = os.umask(0o077)
    os.umask(mask)
    p = subprocess.Popen([EVIDENCE, "/bin/sh", "-c", 'umask "$1"; shift; exec "$@"',
                          "counter", format(mask, "o"), *command], stdout=subprocess.PIPE,
                         stderr=subprocess.STDOUT, text=True)
    line = p.stdout.readline()
    print(line, end="", flush=True)
    folder = Path(line.strip().split()[-1])
    if not folder.is_dir():
        p.wait()
        raise RuntimeError("missing evidence directory")
    return p, folder


def main():
    proc, raw = evidence(["target/release/aether", "run", "counter", "-l", "--hold", "10"])
    session = None
    tools = {}
    slots = {}
    first = None
    begin = time.monotonic()
    while proc.poll() is None:
        time.sleep(.25)
        if time.monotonic() - begin > 120:
            break  # The supervised CLI retains ownership of teardown.
        if session is None:
            path = raw / "stdout.log"
            if not path.exists():
                continue
            match = re.search(r"^evidência (.*)$", path.read_text(), re.M)
            if not match:
                continue
            session = Path(match[1])
            if (session.parent != ROOT or not re.fullmatch("activity-[0-9a-f]{32}", session.name)
                    or session.is_symlink()):
                raise ValueError("unexpected session")
        trace = session / "activation.jsonl"
        if not trace.exists():
            continue
        events = [json.loads(v) for v in trace.read_bytes().splitlines() if v.endswith(b"}")]
        live = born(events)
        now = time.monotonic_ns()
        with (session / "memory.jsonl").open("a") as out:
            print(json.dumps(sample(live, slots, now), separators=(",", ":")), file=out)
        if any(e["event"] in ("session.stop.requested", "core.visual.finish") for e in events):
            continue
        preview = session / "preview.stdout"
        if not first and preview.exists() and "presented=" in preview.read_text():
            first = now
        for pid, (role, start) in live.items():
            if role not in ROLES or not identity(pid, start):
                continue
            if role == "managed" and "stacks" not in tools and not first:
                cmd = ["/usr/bin/sample", str(pid), "2", "10", "-mayDie", "-file", session / "managed.sample"]
                tools["stacks"] = evidence(cmd)
            # One map per tick, after first presentation. Never overlap maps.
            if (first and role not in tools and all(p.poll() is not None for p, _ in tools.values())
                    and role != "installer"):
                tools[role] = evidence(["/usr/bin/vmmap", "-summary", str(pid)])
                break
    print(proc.communicate()[0], end="")
    statuses = {}
    for name, (worker, path) in tools.items():
        print(worker.communicate()[0], end="")
        statuses[name] = dict(evidence=path.name, exit=worker.returncode)
    if proc.returncode or not session:
        raise RuntimeError("Counter failed")
    d = public_sample(session)
    d.pop("batch")
    events = list(map(json.loads, (session / "activation.jsonl").read_text().splitlines()))
    group(events)
    remaining = [role for pid, (role, start) in born([e for e in events if e["event"].endswith(".started")]).items()
                 if identity(pid, start) is not None]
    origin, = [e["monotonic_ns"] for e in events if e["event"] == "session.prepare"]
    finish, = [e["monotonic_ns"] for e in events if e["event"] == "core.visual.finish"]
    timebase, = {tuple(e["timebase"]) for e in events if "timebase" in e}
    rows = list(map(json.loads, (session / "memory.jsonl").read_text().splitlines()))
    memory = summarize(rows, origin+round(d["ms"]["metal.presented"]*1e6), finish)
    print(json.dumps(dict(profile=d, tools=statuses, remaining=remaining, raw=raw.name,
                          memory=memory, timebase=timebase, coverage=[len(memory), d["resources"]["started"]])))
    if remaining or set(statuses) != {"stacks", "managed", "activity-probe", "preview"} or any(
            r["exit"] for r in statuses.values()):
        raise RuntimeError("incomplete native coverage or residual worker")


if __name__ == "__main__":
    main()
