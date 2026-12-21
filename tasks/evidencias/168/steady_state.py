"""Steady-state cost of SystemServer's threads after unlock (AET-168, A2).

Opens the Counter once per round with the Mac idle. After USER_UNLOCKED plus
<settle> seconds it takes a first sample, and <window> seconds later a second
one. Each sample has two parts:

- an ART thread dump through SIGQUIT (lab only), giving name, state, utm and
  stm for every Java thread;
- proc_pid_rusage of the SystemServer host process: CPU, idle and interrupt
  wakeups, footprint, plus its thread count.

`report` subtracts the two samples per thread name and prints the busiest
threads, with the process totals over the window. It changes nothing in the
runtime and costs nothing outside these runs.

usage:
  steady_state.py run <rounds> <settle> <window> <outdir> <binary>
  steady_state.py report <outdir>

Only the instrumented session is observed: no desktop capture and no global
events.
"""
import collections
import ctypes
import json
import re
import shutil
import signal
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
WORKSPACE = ROOT / "target/differential"
SERVER = "__hosted linux-launch dex-high-heap"
COUNTER = ["run", "dev.aether.probes.counter", "-l", "--hold"]


class RusageV2(ctypes.Structure):
    _fields_ = [("uuid", ctypes.c_uint8 * 16), *[(name, ctypes.c_uint64) for name in (
        "user_time", "system_time", "pkg_idle_wkups", "interrupt_wkups", "pageins", "wired_size",
        "resident_size", "phys_footprint", "proc_start_abstime", "proc_exit_abstime",
        "child_user_time", "child_system_time", "child_pkg_idle_wkups", "child_interrupt_wkups",
        "child_pageins", "child_elapsed_abstime", "diskio_bytesread", "diskio_byteswritten")]]


LIBPROC = ctypes.CDLL("/usr/lib/libproc.dylib")


class ThreadInfo(ctypes.Structure):
    _fields_ = [("user", ctypes.c_uint64), ("system", ctypes.c_uint64),
                *[(name, ctypes.c_int32) for name in ("cpu", "policy", "run", "flags", "sleep",
                                                       "curpri", "priority", "maxpriority")],
                ("name", ctypes.c_char * 64)]


def host_threads(pid):
    """Host thread id -> (pthread name, user + system ns), PROC_PIDTHREADID64INFO."""
    ids = (ctypes.c_uint64 * 1024)()
    size = LIBPROC.proc_pidinfo(int(pid), 28, 0, ids, ctypes.sizeof(ids))
    threads = {}
    for index in range(max(0, size) // 8):
        info = ThreadInfo()
        if LIBPROC.proc_pidinfo(int(pid), 15, ctypes.c_uint64(ids[index]), ctypes.byref(info),
                                ctypes.sizeof(info)) == ctypes.sizeof(info):
            threads[str(ids[index])] = (info.name.decode(errors="replace"), info.user + info.system)
    return threads


def rusage(pid):
    info = RusageV2()
    if LIBPROC.proc_pid_rusage(int(pid), 2, ctypes.byref(info)) != 0:
        return None
    threads = subprocess.run(["ps", "-M", "-p", str(pid)], capture_output=True, text=True).stdout
    timebase = subprocess.run(["sysctl", "-n", "hw.tbfrequency"], capture_output=True, text=True).stdout
    return {"user_ns": info.user_time, "system_ns": info.system_time, "idle_wakeups": info.pkg_idle_wkups,
            "interrupt_wakeups": info.interrupt_wkups, "footprint": info.phys_footprint,
            "threads": max(0, len(threads.splitlines()) - 1), "monotonic": time.monotonic(),
            "tbfrequency": int(timebase or 0), "host_threads": host_threads(pid)}


def newest_session(after):
    found = [p for p in WORKSPACE.glob("activity-*") if p.is_dir() and p.stat().st_mtime >= after]
    return max(found, key=lambda p: p.stat().st_mtime) if found else None


def wait_line(path, marker, deadline):
    while time.monotonic() < deadline:
        if path.exists() and marker in path.read_bytes():
            return True
        time.sleep(0.05)
    return False


def capture(binary, settle, window, out):
    out.mkdir(parents=True)
    started = time.time()
    samples = []
    ok = False
    with (out / "run.stdout").open("wb") as so, (out / "run.stderr").open("wb") as se:
        hold = str(int(settle + window + 15))
        child = subprocess.Popen([binary, *COUNTER, hold], cwd=ROOT, stdout=so, stderr=se)
        deadline = time.monotonic() + 90
        session = None
        while session is None and time.monotonic() < deadline:
            session = newest_session(started)
            time.sleep(0.05)
        log = session / "managed.stderr" if session else None
        if log and wait_line(log, b"broadcastIntent-0-android.intent.action.USER_UNLOCKED", deadline):
            pid = subprocess.run(["pgrep", "-f", SERVER], capture_output=True, text=True).stdout.split()
            if pid:
                time.sleep(settle)
                for index in range(2):
                    sample = rusage(pid[0])
                    marker = log.stat().st_size
                    signal_ok = True
                    try:
                        subprocess.run(["kill", "-QUIT", pid[0]], check=True)
                    except subprocess.CalledProcessError:
                        signal_ok = False
                    samples.append({"rusage": sample, "offset": marker, "signal": signal_ok})
                    if index == 0:
                        time.sleep(window)
                time.sleep(2)
                ok = all(s["rusage"] and s["signal"] for s in samples)
        code = child.wait()
    if session is not None and session.is_dir():
        shutil.move(str(session), str(out / session.name))
    (out / "samples.json").write_text(json.dumps({"window": window, "samples": samples}))
    (out / "exit.txt").write_text(f"{code} captured={ok}\n")
    return code == 0 and ok


THREAD = re.compile(rb'^"(?P<name>[^"]*)".*?(?:tid=\d+ )?(?P<state>[A-Za-z]+)?$')
TIMES = re.compile(rb"utm=(\d+) stm=(\d+)")


def dumps(log, offsets):
    """Per dump, {thread name: (state, utm + stm ticks)} from ART's SIGQUIT output."""
    data = log.read_bytes()
    result = []
    for start in offsets:
        begin = data.find(b"----- pid ", start)
        end = data.find(b"----- end ", begin)
        threads = {}
        name = state = None
        for line in data[begin:end].splitlines():
            line = re.sub(rb"^\d\d-\d\d [\d:.]+ +\d+ +\d+ \w [^:]+: (?:\S+\.cc:\d+ )?", b"", line)
            if line.startswith(b'"'):
                name = line.split(b'"')[1].decode(errors="replace")
                state = line.rsplit(b" ", 1)[-1].decode(errors="replace")
            match = TIMES.search(line)
            if match and name is not None:
                key = name
                while key in threads:
                    key += "'"
                threads[key] = (state, int(match[1]) + int(match[2]))
                name = None
        result.append(threads)
    return result


def report(outdir):
    rows = collections.defaultdict(list)
    hosts = collections.defaultdict(list)
    totals = []
    for capture_dir in sorted(p for p in Path(outdir).iterdir() if p.is_dir()):
        meta = capture_dir / "samples.json"
        logs = list(capture_dir.glob("activity-*/managed.stderr"))
        if not meta.exists() or not logs:
            continue
        info = json.loads(meta.read_text())
        samples = info["samples"]
        if len(samples) != 2 or not all(s["rusage"] for s in samples):
            continue
        first, second = dumps(logs[0], [s["offset"] for s in samples])
        for name, (state, ticks) in second.items():
            rows[name].append((ticks - first.get(name, (None, 0))[1], state))
        a, b = samples[0]["rusage"], samples[1]["rusage"]
        # Busiest host threads by name, the unnamed ones ranked by id order.
        deltas = []
        for key, (name, ns) in b.get("host_threads", {}).items():
            before = a.get("host_threads", {}).get(key)
            if before:
                deltas.append((name or "(unnamed)", (ns - before[1]) / 1e6))
        named = collections.defaultdict(float)
        for name, ms in deltas:
            named[name] += ms
        for name, ms in named.items():
            hosts[name].append(ms)
        seconds = b["monotonic"] - a["monotonic"]
        totals.append({
            "capture": capture_dir.name, "seconds": round(seconds, 2),
            # proc_pid_rusage times are Mach ticks of hw.tbfrequency.
            "cpu_ms": round(((b["user_ns"] + b["system_ns"]) - (a["user_ns"] + a["system_ns"]))
                            * 1e3 / a["tbfrequency"], 1),
            "idle_wakeups_per_s": round((b["idle_wakeups"] - a["idle_wakeups"]) / seconds, 1),
            "interrupt_wakeups_per_s": round((b["interrupt_wakeups"] - a["interrupt_wakeups"]) / seconds, 1),
            "threads": [a["threads"], b["threads"]], "java_threads": [len(first), len(second)],
            "footprint_mib": [round(a["footprint"] / 2**20, 1), round(b["footprint"] / 2**20, 1)]})
    for total in totals:
        print(json.dumps(total))
    print("host thread\tcaptures\tmedian_ms\tmax_ms")
    for name, values in sorted(hosts.items(), key=lambda item: -sorted(item[1])[len(item[1]) // 2])[:12]:
        values = sorted(values)
        print(f"{name}\t{len(values)}\t{values[len(values) // 2]:.1f}\t{values[-1]:.1f}")
    print("thread\tcaptures\tmedian_ticks\tmax_ticks\tstate")
    ranked = sorted(rows.items(), key=lambda item: -sorted(t for t, _ in item[1])[len(item[1]) // 2])
    for name, values in ranked[:40]:
        ticks = sorted(t for t, _ in values)
        print(f"{name}\t{len(values)}\t{ticks[len(ticks) // 2]}\t{ticks[-1]}\t{values[-1][1]}")


def main():
    if sys.argv[1] == "report":
        report(sys.argv[2])
        return
    rounds, settle, window, outdir, binary = (int(sys.argv[2]), float(sys.argv[3]), float(sys.argv[4]),
                                              Path(sys.argv[5]), sys.argv[6])
    outdir.mkdir(parents=True)
    for number in range(rounds):
        ok = capture(binary, settle, window, outdir / f"counter-{number:02d}")
        print(f"counter-{number:02d} {'ok' if ok else 'FAILED'}", flush=True)


if __name__ == "__main__":
    main()
