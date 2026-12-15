"""Activity Probe startup lab. Run from the repository root through evidence-run."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import re
import select
import statistics
import subprocess
import time

from home_campaign import APK, ROOT, launch, EVIDENCE
from home_results import EXPECTED, results, write

REF = "tests/differential/reference.sh"
PACKAGE = "dev.aether.activityprobe"
CLIENT = ROOT / "client/activity-probe.apk"
ADB = Path(os.environ.get("ANDROID_HOME", os.environ.get("ANDROID_SDK_ROOT",
           Path.home() / "Library/Android/sdk"))) / "platform-tools/adb"
EVENTS = EXPECTED.decode().splitlines()


def run(*args, timeout=90):
    result = subprocess.run(args, check=True, text=True, stdout=subprocess.PIPE, timeout=timeout)
    return result.stdout.strip()


def ms(start):
    return round((time.monotonic_ns() - start) / 1e6, 3)


def guest_events(log, warm_pid):
    calls = []
    starts = {}
    for line in log.splitlines():
        match = re.match(r"^(\d+)\.(\d{6})\s+(\d+)\s+(\d+)\s+\w\s+(\w+)\s*: (.*)$", line.strip())
        if not match:
            continue
        sec, us, pid, tid, tag, body = match.groups()
        stamp = int(sec)*1000000 + int(us)
        if tag == "am_proc_start":
            fields = body.strip("[]").split(",")
            if len(fields) >= 4 and fields[3] == PACKAGE:
                if starts:
                    raise ValueError("duplicate process start")
                starts[fields[1]] = stamp
        if tag == "AetherActivityProbe":
            if pid != tid:
                raise ValueError("callback outside main thread")
            calls.append((pid, stamp, body))
    expected = EVENTS[1:] if warm_pid else EVENTS
    if [c[2] for c in calls] != expected or len({c[0] for c in calls}) != 1:
        raise ValueError(f"unexpected lifecycle ({len(calls)} events)")
    pid = calls[0][0]
    if warm_pid and (pid != warm_pid or starts):
        raise ValueError("cached process replaced")
    stamps = [c[1] for c in calls]
    if not warm_pid:
        if set(starts) != {pid}:
            raise ValueError("missing or ambiguous process start")
        stamps.insert(0, starts[pid])
    if stamps != sorted(stamps):
        raise ValueError("guest clock discontinuity")
    metrics = dict(pid=int(pid), events=len(calls), create_resume_ms=(stamps[-4]-stamps[-6])/1000,
                   resume_destroy_ms=(stamps[-1]-stamps[-4])/1000)
    if not warm_pid:
        metrics.update(proc_application_ms=(stamps[1]-stamps[0])/1000,
                       application_create_ms=(stamps[2]-stamps[1])/1000)
    return metrics


def collect(serial, since, adb, row):
    command = [ADB, "-s", serial, "logcat", "-b", "events", "-b", "main", "-v", "threadtime",
               "-v", "epoch", "-v", "usec", "-T", since, "AetherActivityProbe:I", "am_proc_start:I", "*:S"]
    with subprocess.Popen(command, stdout=subprocess.PIPE) as stream:
        try:
            start = time.monotonic_ns()
            launch = adb("shell", "am", "start", "-W", "-n", PACKAGE+"/.ProbeActivity",
                         "-a", PACKAGE+".RUN", "-d", "aether-probe://activity/open", "--es", "probe", "first")
            row["am_return_ms"] = ms(start)
            if "Status: ok" not in launch.splitlines():
                raise ValueError(launch)
            log = bytearray()
            while len(log) < 1024*1024:
                remaining = 30 - ms(start)/1000
                if remaining <= 0 or not select.select([stream.stdout], [], [], remaining)[0]:
                    break
                chunk = os.read(stream.stdout.fileno(), 65536)
                if not chunk:
                    break
                log.extend(chunk)
                if b"destroy finishing=true\n" in log:
                    break
            row["destroy_observed_ms"] = ms(start)
            text = log.decode()
            for line in text.splitlines():
                if "AetherActivityProbe" in line or PACKAGE in line:
                    print(line, flush=True)
            return text
        finally:
            stream.terminate()


def emulator(out, pairs):
    if run(REF, "serial"):
        raise RuntimeError("dedicated reference already running")
    serial = None
    start = time.monotonic_ns()
    try:
        run(REF, "start", timeout=640)
        boot = ms(start)
        serial = run(REF, "serial")
        if not serial:
            raise RuntimeError("missing reference")
        print(run(REF, "check"), flush=True)
        def adb(*args):
            return run(ADB, "-s", serial, *args)
        if "package:" + PACKAGE in adb("shell", "pm", "list", "packages", PACKAGE).splitlines():
            raise RuntimeError("fixture already installed")
        start = time.monotonic_ns()
        if "Success" not in adb("install", str(CLIENT)):
            raise RuntimeError("install failed")
        try:
            record(out, dict(mode="avd-provision", boot_observed_ms=boot, install_ms=ms(start), ok=1))
            for pair in range(pairs):
                adb("shell", "am", "force-stop", "--user", "0", PACKAGE)
                last_pid = None
                for warm in (False, True):
                    row = dict(mode="avd-cached" if warm else "avd-ready", pair=pair, ok=0)
                    since = adb("shell", "date", "+%s.%N")
                    try:
                        log = collect(serial, since, adb, row)
                        row.update(guest_events(log, last_pid))
                        last_pid = str(row["pid"])
                        row["ok"] = 1
                    except ValueError as exc:
                        row["failure"] = str(exc)
                    finally:
                        record(out, row)
                    if not row["ok"]:
                        raise RuntimeError("reference lifecycle mismatch")
        finally:
            if "Success" not in adb("uninstall", PACKAGE):
                raise RuntimeError("uninstall failed")
    finally:
        stop_reference(out, serial)


def stop_reference(out, serial):
    current = run(REF, "serial")
    if not current or (serial and current != serial):
        record(out, dict(mode="avd-stop", ok=0, failure="missing or changed serial"))
        raise RuntimeError("cannot identify reference at shutdown")
    start = time.monotonic_ns()
    response = run(REF, "stop")
    accepted = response == current + " encerrado"
    record(out, dict(mode="avd-stop", stop_return_ms=ms(start), ok=int(accepted)))
    if not accepted:
        raise RuntimeError("reference stop not acknowledged")


def record(out, row):
    print(json.dumps(dict(row, apk=APK)), file=out, flush=True)
    print(row, flush=True)


def hosted(out, pairs, installed=None):
    os.environ.update(AETHER_TEST_NO_WALLPAPER="1", AETHER_TEST_PREPARE_AUDIO="1")
    failed = False
    local = installed is not None and os.environ.get("AETHER_TEST_LOCAL_CODECS") == "1"
    for pair in range(pairs):
        modes = ("direct",) if installed else ("window", "launch-app")
        for mode in modes[::-1] if pair % 2 else modes:
            run_info = launch(mode, 1, True, installed=installed)
            directory = Path(run_info["directory"])
            evidence = EVIDENCE.parents[1] / "logs" / run_info["evidence"]
            with (evidence / "stderr.log").open(errors="replace") as log:
                rebuilt = int(any("Compiling aether v" in line for line in log))
            data = results(run_info, [])
            wall = (evidence / "exit.txt").stat().st_mtime - evidence.stat().st_birthtime
            gap = data["clock_gap"] or abs(wall*1000-data["command_ms"]) > 1000
            ok = not data["exit"] and data["secure"] and data["gate"] == "normal" and data["events"] == 7
            failed |= not ok or gap
            row = dict(mode="aether-reopen-"+mode+("-local" if local else ""), pair=pair, ok=int(ok), rebuilt=rebuilt,
                       clock_gap=int(gap), run=data["run"], evidence=data["evidence"], events=data["events"])
            marks = {m["event"]: m["monotonic_ns"] for m in
                     map(json.loads, (directory/"activation.jsonl").read_text().splitlines())}
            marks["command"] = run_info["start"]
            for metric, start, end in (
                ("request_spawn_ms", "command", "activity.spawn"),
                ("spawn_application_observed_ms", "activity.spawn", "activity.application.observed"),
                ("application_create_observed_ms", "activity.application.observed", "activity.create.observed"),
                ("create_resume_observed_ms", "activity.create.observed", "activity.resume.observed"),
                ("request_application_ms", "command", "activity.application.observed"),
                ("request_destroy_ms", "command", "activity.destroy.observed"),
                ("withdrawal_ms", "session.stop.requested", "session.readiness.withdrawn"),
            ):
                if start in marks and end in marks:
                    row[metric] = round((marks[end]-marks[start])/1e6, 3)
            for key in ("cpu_ms","threads","idle_wakeups","interrupt_wakeups","footprint_bytes",
                        "workers","audio_reject","jni_audio_errors","sf_reject","timeout30"):
                if key in data:
                    row[key] = data[key]
            record(out, row)
            if not data["secure"]:
                raise RuntimeError("settings changed")
    if failed:
        raise SystemExit("hosted trial failed or clock discrepancy")


def summary(rows):
    for mode in sorted({r["mode"] for r in rows}):
        group = [r for r in rows if r["mode"] == mode]
        valid = [r for r in group if r["ok"] and not r.get("rebuilt") and not r.get("clock_gap")]
        for key in sorted({k for r in group for k in r if k.endswith(("_ms","_bytes","_wakeups"))
                           or k in ("threads","workers")}):
            values = sorted(r[key] for r in valid if key in r)
            item = dict(mode=mode, metric=key, attempts=len(group), failed=sum(not r["ok"] for r in group),
                        n=len(values))
            if values:
                med = statistics.median(values)
                item.update(median=round(med,3), mad=round(statistics.median(abs(x-med) for x in values),3),
                            p90=values[math.ceil(.90*len(values))-1], p95=values[math.ceil(.95*len(values))-1])
            yield item


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("output", type=Path)
    p.add_argument("--pairs", type=int, default=3)
    action = p.add_mutually_exclusive_group()
    action.add_argument("--direct", type=Path, nargs=2, metavar=("VOLUME", "CLIENT"))
    action.add_argument("--avd", action="store_true")
    action.add_argument("--summarize", type=Path, nargs="+")
    args = p.parse_args()
    if args.summarize:
        rows = [json.loads(line) for path in args.summarize for line in path.read_text().splitlines()]
        if not rows or any(r["apk"] != APK for r in rows):
            p.error("missing samples or APK mismatch")
        write(args.output, list(summary(rows)))
    else:
        client = args.direct[1] / "activity-probe.apk" if args.direct else CLIENT
        if args.pairs < 1 or hashlib.sha256(client.read_bytes()).hexdigest() != APK:
            p.error("requires the pinned client and a positive pair count")
        with args.output.open("x") as out:
            if args.avd:
                emulator(out, args.pairs)
            else:
                hosted(out, args.pairs, args.direct)
