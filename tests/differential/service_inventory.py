"""Replay supervised startup into independent lifecycle, thread and Binder records."""
import argparse
from collections import defaultdict
import hashlib
import json
from pathlib import Path
import re

from home_profile import STAMP, END
from visual_metrics import summarize, require_cleanup

SOURCE_SHA = "9c25841942a67ba8eb23cb2f34ed8ff3751c39aa5e84b3e3bb1d0a0faeeb675d"
CLASS = r"[A-Za-z_$][\w.$]+"
CALLBACK = re.compile(rf"(OnBootPhase_\d+|ssm\.on\w+User-0(?:_\{{[|A-Za-z]+\}})?)_({CLASS})$")
START = re.compile(rf"^\S+ \S+ +(\d+) +(\d+) I SystemServiceManager: Starting ({CLASS})$")
OFFER = re.compile(r"binder-offer us=(\d+) pid=(\d+) name=([\w./-]+)$")
INTEREST = re.compile(r"binder-interest us=(\d+) pid=(\d+) role=([\w.-]+) name=([\w./-]+) code=([12])$")
FIRST = re.compile(r"binder-first us=(\d+) pid=(\d+) role=([\w.-]+) name=([\w./-]+) code=(\d+) since_offer_us=(\d+)$")


def route(name):
    # Review targets, never a dynamic startup policy. Preserve unknown contracts.
    simple = name.split("$")[0].split(".")[-1]
    if simple in {"window", "input", "inputflinger", "display", "SurfaceFlinger", "SurfaceFlingerAIDL",
                  "DisplayManagerService", "WindowManagerService", "InputManagerService"}:
        return "rust"
    if simple in {"audio", "AudioService", "VibratorManagerService", "BatteryService",
                  "LightsService", "SensorService", "PowerManagerService", "ThermalManagerService",
                  "TimeDetectorService", "TimeZoneDetectorService", "ColorDisplayService"}:
        return "host"
    if simple in {"activity", "activity_task", "package", "mount", "vold", "installd", "user",
                  "StorageManagerService", "ActivityTaskManagerService", "ActivityManagerService",
                  "UserManagerService", "PackageManagerService", "Installer", "PackageInstallerService",
                  "LockSettingsService", "AccessibilityManagerService", "InputMethodManagerService"}:
        return "qgk"
    if simple in {"CameraServiceProxy", "DockObserver", "DreamManagerService", "GestureLauncherService", "AdbService",
                  "TestHarnessModeService", "RebootReadinessManagerService", "RecoverySystemService"}:
        return "removal-review"
    return "upstream"


def lifecycle(lines, pid):
    rows = {}
    threads = defaultdict(list)
    def service(name):
        return rows.setdefault(name, dict(target=route(name), starts=[], callbacks={}))
    for number, line in enumerate(lines, 1):
        start = START.fullmatch(line)
        if start and int(start[1]) == pid:
            service(start[3])["starts"].append([number, int(start[2])])
        match = STAMP.match(line)
        if not match or int(match[5]) != pid or match[7] != "V":
            continue
        end = END.fullmatch(match[9])
        if not end:
            continue
        tid, label, duration = int(match[6]), end[1], int(end[2])
        callback = CALLBACK.fullmatch(label)
        if callback:
            service(callback[2])["callbacks"].setdefault(callback[1], []).append([number, tid, duration])
        elif label.startswith(("OnBootPhase_", "ssm.on")) and "_" in label.split("_",1)[-1] and "." in label:
            raise ValueError("unclassified lifecycle callback")
        elif re.fullmatch(r"[\w.$: /-]+", label):
            threads[tid].append([number, match[8], label, duration])
    return rows, dict(threads)


def interests(lines, app_pid):
    """A manager lookup can precede publication or return no object at all."""
    seen = set()
    results = []
    for line in lines:
        if not line.startswith("binder-interest "):
            continue
        m = INTEREST.fullmatch(line)
        if not m:
            raise ValueError("unrecognized Binder interest")
        pid = int(m[2])
        key = (pid, m[3], m[4], m[5])
        if key in seen:
            raise ValueError("duplicate first lookup")
        seen.add(key)
        results.append(dict(sender_pid=pid, role=m[3], app=pid == app_pid, name=m[4],
                            code=int(m[5]), us=int(m[1])))
    return results


def binder(lines, app_pid):
    offers = {}
    for line in lines:
        if m := OFFER.fullmatch(line):
            key = (m[3], int(m[1]))
            if key in offers:
                raise ValueError("ambiguous service generation")
            offers[key] = dict(name=m[3], target=route(m[3]), owner_pid=int(m[2]),
                               offered_us=int(m[1]), first=[])
        elif m := FIRST.fullmatch(line):
            start = int(m[1]) - int(m[6])
            if (m[4], start) not in offers:
                raise ValueError("dispatch without corresponding offer")
            offers[m[4], start]["first"].append(dict(sender_pid=int(m[2]), role=m[3],
                app=int(m[2]) == app_pid, code=int(m[5]), us=int(m[1]), delay_us=int(m[6])))
        elif line.startswith(("binder-offer ", "binder-first ")):
            raise ValueError("unrecognized Binder observation")
    return list(offers.values())


def inventory(session):
    metrics = summarize(session)
    require_cleanup(metrics)
    app, = metrics["activity_pids"]
    managed, = [e["pid"] for e in map(json.loads, (session/"activation.jsonl").read_text().splitlines())
                if e["event"] == "managed.spawn"]
    rows, threads = lifecycle((session/"managed.stderr").read_text(errors="replace").splitlines(), managed)
    lines = (session/"authority.stderr").read_text(errors="replace").splitlines()
    offers = binder(lines, app)
    if not any(c["app"] for o in offers for c in o["first"]) or not rows or managed not in threads:
        raise ValueError("missing lifecycle, Binder observation or main thread")
    return dict(generation=session.name, managed_pid=managed, app_pid=app, services=rows,
                timing_threads=threads, offers=offers, interests=interests(lines, app))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("session", type=Path)
    p.add_argument("source", type=Path)
    args = p.parse_args()
    if hashlib.sha256(args.source.read_bytes()).hexdigest() != SOURCE_SHA:
        p.error("unexpected Android 15 r1 SystemServer source")
    data = inventory(args.session)
    # Only source positions and call categories. Preserve branch annotations
    # from the separate AOSP closure audit. Never infer execution from source.
    pattern = re.compile(r"\b(t\.traceBegin|SystemServerInitThreadPool\.submit|"
                         r"(?:LocalServices|ServiceManager)\.(?:addService|getService|waitForService)|"
                         r"mSystemServiceManager\.(?:startServiceFromJar|startService|startBootPhase)|"
                         r"ConcurrentUtils\.waitForFutureNoInterrupt|System\.loadLibrary|"
                         r"new (?:HandlerThread|Thread|ServiceThread))\s*\(")
    data["source"] = dict(sha256=SOURCE_SHA, sites=[
        [i, m[1]] for i, line in enumerate(args.source.read_text().splitlines(), 1)
        if not line.strip().startswith(("//", "*", "/*")) for m in pattern.finditer(line)])
    # One JSON record per component for reviewable diffs and partial replay.
    for key in ("services", "timing_threads", "offers", "source"):
        part = data.pop(key)
        if key == "offers":
            rows = part
        elif key == "source":
            rows = [dict(digest=part["sha256"], sites=part["sites"])]
        else:
            rows = [dict(name=k, evidence=v) for k,v in sorted(part.items())]
        for row in rows:
            print(json.dumps(dict(kind=key, **row), separators=(",", ":")))
    print(json.dumps(dict(kind="session", **data), separators=(",", ":")))
