"""Independent per-run gates and stratified statistics. Never override session exits."""
import argparse
import csv
import json
from pathlib import Path
import re
import runpy
import statistics

HERE = Path(__file__).parent
check = runpy.run_path(str(HERE / "activity-shutdown.py"))["check"]
counter = runpy.run_path(str(HERE / "activation-report.py"))["counters"]
REFERENCE = Path("target/differential/activity-installer-unlock-030")
EXPECTED = (HERE.parent / "fixtures/activity-probe/events.expected").read_bytes()


def results(row, workers):
    d = Path(row["directory"])
    mode = row["mode"]
    data = dict(run=d.name[-8:], evidence=row["evidence"], mode=mode,
                opt=int(row["optimized"]), trace=int(row["counters"]), exit=row["exit"],
                secure=int(row["before"] == row["after"]), command_ms=(row["end"]-row["start"])//10**6)
    trace = d / "activation.jsonl"
    marks = {s["event"]: s for s in map(json.loads, trace.read_text().splitlines())}
    times = {k: v["monotonic_ns"] for k, v in marks.items()}
    times["command"] = row["start"]
    blocked = mode == "observe-locked" or "control.transient.observed" in marks
    case = ("locked" if mode == "observe-locked" else "transient") if blocked else "normal"
    home = mode if mode in ("window", "transient", "direct") else "original"
    data["gate"] = "failed"
    data["events"] = 0
    def read(file):
        return (d/file).read_text(errors="replace") if (d/file).exists() else ""
    server = read("managed.stderr")
    shell = read("installer.stdout")
    gfx = read("authority.stderr")
    events = d / "activity-events.txt"
    if events.exists():
        data["events"] = len(events.read_bytes().splitlines())
    try:
        check(trace, case, True, home)
        if home in ("window", "transient"):
            pid = marks["home.spawn"]["pid"]
            callbacks = re.findall(rf"^\S+ +\S+ +{pid} +{pid} I AetherHomeProbe *: (.*)$",
                                   read("home-probe.stderr"), re.M)
            if callbacks[:3] != ["create uid=10010 unlocked=false", "start", "resume"]:
                raise ValueError("unverified HOME identity or lifecycle")
            if home == "transient" and callbacks[3:] != ["pause", "stop", "destroy finishing=true"]:
                raise ValueError("NoDisplay did not finish")
        if home == "direct":
            if ("direct: signed component waiting for user" not in shell or "HOME" in shell
                    or "headless: storage handler ready with vold" not in read("managed.stdout")
                    or "UNLOCK_USER lost from vold reset" in server
                    or "headless: main idle, phase 600, no resumed activity" not in read("managed.stdout")
                    or "BOOT TIMEOUT" in server):
                raise ValueError("missing or invalid direct idle")
        elif not blocked and not re.search(r"HOME WaitResult result=0 timeout=false .*totalTime=[1-9]\d*", shell):
            raise ValueError("no positive draw time")
        if blocked:
            if events.exists() or "user locked and component unavailable" not in shell:
                raise ValueError("missing negative observation")
        else:
            if ("user 0 unlocked=true" not in shell or "Starting phase 1000" not in server
                    or "ActivityManager accepted dev.aether.activityprobe/.ProbeActivity" not in shell
                    or not events.exists() or events.read_bytes() != EXPECTED or len(EXPECTED.splitlines()) != 7
                    or any((REFERENCE/name).read_bytes() != EXPECTED for name in ("events.txt", "binder-events.txt"))):
                raise ValueError("missing unlock or differential")
        data["gate"] = case
    except (KeyError, ValueError) as exc:
        print(d, exc)
    for key, start, end in (
        ("first_ms", "command", "activity.application.observed"),
        ("session_ms", "session.prepare", "activity.application.observed"),
        ("shell_ms", "launch.prepare", "activity.application.observed"),
        ("prepare_ms", "command", "session.prepare"),
        ("services_ms", "managed.spawn", "launch.prepare"),
        ("home_ms", "home.spawn", "zygote.boot_completed"),
        ("apk_ms", "activity.spawn", "activity.application.observed"),
        ("cycle_ms", "command", "activity.destroy.observed"),
        ("stop_ms", "session.stop.requested", "session.readiness.withdrawn")):
        if start in times and end in times:
            data[key] = round((times[end]-times[start])/1e6, 2)
    for key, text, pat in (
        ("audio_ms", server, r"StartAudioService took to complete: (\d+)ms"),
        ("draw_ms", shell, r"timeout=false .*totalTime=(\d+)"),
        ("queries", shell, r"queries=(\d+)")):
        match = re.search(pat, text)
        if match:
            data[key] = int(match[1])
    wait = re.search(r"waitNs=(\d+)", shell)
    data["clock_gap"] = int(bool(wait and "shell.wait.end" in times and
                                 int(wait[1]) > times["shell.wait.end"]-times["shell.spawn"]))
    data.update(audio_reject=read("audio.stderr").count("audio: rejected"),
                metrics=server.count("Waiting for service 'media.metrics'"),
                timeout30=server.count("BOOT TIMEOUT"), timeout_launch=server.count("Launch timeout has expired"),
                android_ui=int("worker.android-ui.started" in marks),
                allocator=int("allocator.ready" in marks), queued=gfx.count("queued layer="),
                sf_reject=gfx.count("layer transaction rejected"),
                allocated=sum(map(int, re.findall(r"allocated Layout .*size: (\d+)", read("graphics-allocator.stderr")))),
                transact=server.count("Java code calling transact"), workers=sum(k.startswith("worker.") and k.endswith(".started") for k in marks))
    data["jni_audio_errors"] = server.count("AudioSystem-JNI: Command failed")
    data["fdtrack_missing"] = int('library "libfdtrack.so" not found' in server)
    data["gc_logged"] = server.count("GC freed")
    pauses = re.findall(r"GC freed .*?paused ([\d.]+)(ms|us|s) total", server)
    if pauses:
        data["gc_pause_ms"] = round(sum(float(n)*{"us":.001,"ms":1,"s":1000}[u] for n,u in pauses),3)
    for key, text, pattern in (("interpreter_ns",read("managed.stdout"),r"carga do intérprete ns (\d+)"),
                               ("package_ms",server,r"StartPackageManagerService took to complete: (\d+)ms"),
                               ("init_ms",server,r"InitBeforeStartServices took to complete: (\d+)ms")):
        match = re.search(pattern,text)
        if match:
            data[key] = int(match[1])
    def timestamps(tag):
        # All three markers are after the timezone switch.
        return [((int(h)*60+int(m))*60+int(s))*1000+int(ms) for h,m,s,ms in
                re.findall(r"^\S+ (\d+):(\d+):(\d+)\.(\d+) +\d+ +\d+ "+tag,server,re.M)]
    displayed = timestamps("I ActivityTaskManager: Displayed ")
    finish = timestamps("D ActivityManagerTiming: FinishBooting")
    timeout = timestamps(r"W WindowManager: \*+ BOOT TIMEOUT")
    if displayed and finish:
        data["idle_gap_ms"] = (finish[0]-displayed[0]+43200000)%86400000-43200000
    if timeout and finish:
        data["boot_timeout_ms"] = (timeout[0]-finish[0])%86400000
    for role, end in (("managed","session.stop.requested"), ("authority","authority.before_stop"),
                      ("android-ui" if home == "original" else "home-probe","home.before_stop"),
                      ("graphics-allocator","allocator.before_stop"), ("activity-probe","activity.destroy.observed"),
                      *((r,r+".before_stop") for r in ("manager","health","lmkd","netd"))):
        start = "worker." + role + ".started"
        if start not in marks or end not in marks:
            continue
        a, b = marks[start], marks[end]
        stats = counter(a,b)
        if "cpu_ns" not in stats:
            continue
        record = dict(run=data["run"], role=role, pid=b["pid"], cpu_ms=round(stats["cpu_ns"]/1e6,2),
                      threads=b.get("threads"), **{k:stats[k] for k in ("idle_wakeups","interrupt_wakeups","footprint_bytes","resident_bytes","pageins")})
        for k in ("disk_read","disk_write","unix_calls","mach_calls","switches"):
            if k in a and k in b:
                record[k] = b[k]-a[k]
        workers.append(record)
        for key in ("cpu_ms","threads","idle_wakeups","interrupt_wakeups","footprint_bytes"):
            if record[key] is not None:
                data[key] = round(data.get(key,0)+record[key],2)
    return data


def write(path, rows):
    with path.open("w") as f:
        out = csv.DictWriter(f, list(dict.fromkeys(k for row in rows for k in row)), delimiter="\t", lineterminator="\n", restval="-")
        out.writeheader()
        out.writerows(rows)


def summary(rows):
    for mode, opt, trace in sorted({(r["mode"],r["opt"],r["trace"]) for r in rows}):
        group = [r for r in rows if (r["mode"],r["opt"],r["trace"]) == (mode,opt,trace)]
        for key in ("first_ms","session_ms","shell_ms","cycle_ms","command_ms","audio_ms","home_ms","draw_ms","stop_ms",
                    "cpu_ms","footprint_bytes","idle_wakeups","interrupt_wakeups","threads","allocated","sf_reject"):
            values = [r[key] for r in group if key in r and r["gate"] != "failed" and not r["clock_gap"]]
            if values:
                med = statistics.median(values)
                yield dict(mode=mode,opt=opt,trace=trace,metric=key,n=len(values),median=round(med,2),
                           mad=round(statistics.median(abs(x-med) for x in values),2),minimum=min(values),maximum=max(values))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("ledger", type=Path)
    p.add_argument("prefix")
    args = p.parse_args()
    workers = []
    rows = [results(json.loads(line), workers) for line in args.ledger.read_text().splitlines()]
    write(Path(args.prefix+".tsv"),rows)
    write(Path(args.prefix+"-workers.tsv"),workers)
    write(Path(args.prefix+"-stats.tsv"),list(summary(rows)))
    if any(r["exit"] or r["gate"] == "failed" for r in rows):
        raise SystemExit(1)
