"""Cold, serial hosted launches. Run from repository root on the provisioned Mac."""
import argparse
import ctypes
import struct
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import time

ROOT = Path("target/differential/home-ab-119")
EVIDENCE = Path.home() / ".local/share/aether-context-tools/bin/evidence-run"
APK = "6b9df64ce8e58022776e63863c0fb9346b14afe7104dad0e6a68c90548a46826"
VARIANTS = ("launch-app", "window", "transient", "observe-locked")


def plan():
    # Counterbalance order, counters and product option within each HOME.
    for block in range(10):
        for offset in range(4):
            mode = VARIANTS[(offset + block) % 4]
            yield mode, block % 2, block not in (2, 3, 6, 7)


def launch(mode, optimized, counters, profile=False, *, installed=None):
    if installed is not None and mode != "direct":
        raise ValueError("single APK volume requires direct launch")
    volume, client = installed or (ROOT / "volume", ROOT / "client")
    if shutil.disk_usage(volume).free < 2 * 1024**3:
        raise RuntimeError("insufficient disk space")
    secure = volume / "data/system/users/0/settings_secure.xml"
    before = hashlib.sha256(secure.read_bytes()).hexdigest()
    mask = os.umask(0o077)
    os.umask(mask)
    cmd = [str(EVIDENCE), "/bin/sh", "-c", 'umask "$1"; shift; exec "$@"',
           "aether", format(mask, "o"), "env", f"AETHER_TEST_HOME_PROFILE={int(installed is None)}",
           "AETHER_TEST_MEDIA_JNI=1", f"AETHER_TEST_NO_MEDIA_METRICS={optimized}",
           f"AETHER_TEST_ACTIVATION_TRACE={int(counters)}", "sh",
           "tests/differential/session-companions.sh", str(volume),
           "D SystemServerTiming: UpdateWatchdogTimeout", "reopen", str(client), APK, mode]
    start = time.monotonic_ns()
    proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    first = proc.stdout.readline()
    print(mode, optimized, counters, first.strip(), flush=True)
    evidence = Path(first.strip().split()[-1])
    if not evidence.is_dir():
        raise RuntimeError(first)
    stdout = evidence / "stdout.log"
    samples = {}
    seen = {}
    while profile and proc.poll() is None:
        time.sleep(.25)
        if not stdout.exists():
            continue
        for line in stdout.read_text().splitlines():
            if re.fullmatch(r"target/differential/aet-030-window-manager-verified-[a-f0-9]{8}", line):
                sample(Path(line), samples, seen)
                break
    print(proc.communicate()[0].strip(), flush=True)
    end = time.monotonic_ns()
    for sampler in samples.values():
        sampler.wait()
    directory, = re.findall(r"^target/differential/aet-030-window-manager-verified-[a-f0-9]{8}$",
                            stdout.read_text(), re.M)
    return dict(mode=mode, optimized=optimized, counters=counters, profile=profile,
                start=start, end=end, directory=directory, evidence=evidence.name,
                exit=proc.returncode, before=before,
                after=hashlib.sha256(secure.read_bytes()).hexdigest())


def threads(pid, start, seen):
    # Darwin proc_info.h PROC_PIDLISTTHREADS / PROC_PIDTHREADINFO.
    # Never persist the raw per-process thread handles returned by libproc.
    host = ctypes.CDLL(None)
    info = (ctypes.c_uint64 * 20)()
    if host.proc_pid_rusage(pid, 2, ctypes.byref(info)) or info[10] != start:
        return []
    ids = (ctypes.c_uint64 * 1024)()
    count = host.proc_pidinfo(pid, 6, 0, ids, ctypes.sizeof(ids))
    buf = ctypes.create_string_buffer(112)
    result = []
    for i in range(count // 8):
        if host.proc_pidinfo(pid, 5, ctypes.c_uint64(ids[i]), buf, 112) == 112:
            user, kernel, state = struct.unpack_from("=QQ8xi", buf)
            slot = seen.setdefault((pid, ids[i]), len(seen))
            result.append([slot, user, kernel, state])
    return result


def sample(directory, samples, seen):
    trace = directory / "activation.jsonl"
    if not trace.exists():
        return
    events = trace.read_text().splitlines()
    if any("session.stop.requested" in line for line in events):
        return
    for line in events:
        if not line.endswith("}"):
            continue
        row = json.loads(line)
        role = row["event"]
        if role not in ("managed.spawn", "home.spawn", "worker.authority.started", "activity.spawn", "shell.spawn"):
            continue
        stamp = time.monotonic_ns()
        snapshot = threads(row["pid"], row.get("start_ticks"), seen)
        if not snapshot:
            continue
        with (directory / "threads.jsonl").open("a") as file:
            print(json.dumps([stamp, role, row["pid"], snapshot]), file=file)
        if role not in samples and role not in ("activity.spawn", "shell.spawn"):
            samples[role] = subprocess.Popen([str(EVIDENCE), "/usr/bin/sample", str(row["pid"]),
                                              "14" if role == "home.spawn" else "65", "10",
                                              "-mayDie", "-file", str(directory / (role + ".sample"))])


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("ledger", type=Path)
    kind = p.add_mutually_exclusive_group()
    kind.add_argument("--profile", action="store_true")
    kind.add_argument("--repeat", action="store_true")
    p.add_argument("--limit", type=int, default=40)
    args = p.parse_args()
    runs = list(plan()) if not args.profile else [(m, opt, True) for opt in range(2) for m in VARIANTS[:2]]
    if args.repeat:
        # Preserve failed attempts. Repeat the affected strata in a separate ledger.
        runs = [("launch-app",1,True), ("transient",0,False), ("window",0,False),
                ("observe-locked",1,True), ("launch-app",0,False)]
    with args.ledger.open("x") as ledger:
        for spec in runs[:args.limit]:
            row = launch(*spec, profile=args.profile)
            print(json.dumps(row), file=ledger, flush=True)
            print(row["directory"], flush=True)
