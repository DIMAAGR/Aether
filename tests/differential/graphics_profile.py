"""Replay one complete M06 cohort without launching Android or mixing clocks."""
import argparse
import json
from pathlib import Path
import re

from home_profile import END, STAMP
from visual_metrics import require_cleanup, summarize, verify_owner

CASES = ("public", "hello", "counter", "input", "keyboard", "layout")
MARKS = ("session.prepare", "managed.spawn", "launch.prepare", "direct.request",
         "activity.authorized", "allocator.ready", "activity.spawn", "worker.preview.started",
         "visual.preview.closed", "session.stop.requested", "session.readiness.withdrawn")


def phases(events, presentation):
    marks = {}
    for event in events:
        key = event["event"]
        if key in MARKS:
            if key in marks:
                raise ValueError(f"duplicate {key}")
            marks[key] = event["monotonic_ns"]
    # On Darwin, Python monotonic and Metal presentedTime use the host uptime.
    # Never correlate the Android wall clock to this axis.
    ordered = [marks[name] for name in MARKS]
    if ordered != sorted(ordered) or not ordered[7] <= presentation <= ordered[8]:
        raise ValueError("mismatched host timebases or unordered session")
    marks["metal.presented"] = presentation
    return {k: round((v-ordered[0])/1e6, 3) for k,v in sorted(marks.items(), key=lambda item:item[1])}


def main_spans(text):
    # Rounding can place the computed start of a child 1 ms before its parent.
    # Match begin/end in trace order across nested tags on this thread only.
    records = [m for line in text.splitlines() if (m := STAMP.match(line)) and m[5] == m[6]]
    main, = {m[5] for m in records if m[7] == "D" and m[9] == "StartServices"}
    stack, rows, gaps = [], [], []
    for match in records:
        if match[5] != main:
            continue
        tag, message = match[8], match[9]
        if match[7] == "D":
            stack.append([tag, message, len(rows), 0, True])
            rows.append(None)
            continue
        end = END.fullmatch(message)
        if not end:
            continue
        name, duration = end[1], int(end[2])
        if not any(entry[:2] == [tag, name] for entry in stack):
            gaps.append([tag, name, duration])
            if stack:
                stack[-1][4] = False
            continue
        while stack[-1][:2] != [tag, name]:
            unmatched = stack.pop()
            gaps.append([*unmatched[:2], None])
            stack[-1][4] = False
        _, _, index, children, complete = stack.pop()
        if stack:
            stack[-1][3] += duration
        # Negative residuals are unresolved rounding or missing events.
        if duration:
            rows[index] = [name, duration, duration-children if complete and children <= duration else None, len(stack)]
    if stack:
        raise ValueError("unclosed main thread spans")
    return [row for row in rows if row], gaps


def sample(directory):
    metrics = summarize(directory)
    require_cleanup(metrics)
    trace = (directory / "preview.stdout").read_text()
    verify_owner(metrics, trace, (directory / "managed.stdout").read_text())
    first = re.search(r"^presented=\d+ time=(\d+\.\d+)$", trace, re.M)
    if not first:
        raise ValueError("missing Metal receipt")
    events = list(map(json.loads, (directory / "activation.jsonl").read_text().splitlines()))
    marks = phases(events, round(float(first[1])*1e9))
    lane, gaps = main_spans((directory / "managed.stderr").read_text(errors="replace"))
    return dict(generation=directory.name, host_ms=marks, resources=metrics,
                main_thread_ms=lane, unmatched=gaps)


def preflight(events, *, dispatch=False, unlock=False, coupled=False, binder=False, offers=False, independent=False):
    order = ("managed.spawn", "package.preflight.ready", "launch.prepare", "shell.spawn",
             "managed.services.observed", "direct.request", "activity.authorized", "activity.spawn")
    if dispatch:
        order = (*order[:4], "storage.dispatch.available", "direct.request", "storage.handler.ready",
                 "activity.idle.confirmed", "environment.admitted", "storage.admitted",
                 "activity.authorized", "activity.spawn")
    if binder:
        if any(e["event"] == "package.preflight.ready" for e in events):
            raise ValueError("mixed package acquisition paths")
        order = (order[0], *order[2:4], "package.binder.acquired", *order[4:])
    if offers:
        order = (order[0], "package.offers.observed", *order[1:])
        if independent:
            at = order.index("shell.spawn") + 1
            order = (*order[:at], "audio.prepare", *order[at:])
    if unlock:
        at = order.index("environment.admitted")
        order = (*order[:at], "user.unlock.observed", *order[at:])
    if coupled:
        at = order.index("user.unlock.observed") + 1
        order = (*order[:at], "core.visual.dispatch", *order[at:])
    marks = {}
    for event in events:
        key = event["event"]
        if key in order:
            if key in marks:
                raise ValueError("duplicate preflight event " + key)
            marks[key] = event["monotonic_ns"]
    if tuple(marks) != order or list(marks.values()) != sorted(marks.values()):
        raise ValueError("missing or unordered preflight")
    return {key: round((stamp - marks["managed.spawn"]) / 1e6, 3) for key, stamp in marks.items()}


def installed_start(events, session_ms):
    initial, = (e for e in events if e["event"] == "session.prepare")
    if "core_uptime_ns" not in initial:
        return {}  # Historical traces and temporary provisioning.
    marks = [*initial["core_uptime_ns"], initial["monotonic_ns"]]
    if (len(marks) != 4 or any(type(value) is not int or value <= 0 for value in marks)
            or sorted(marks) != marks):
        raise ValueError("invalid QuickCore uptime sequence")
    start, resolved, spawn, prepared = marks
    return {"catalog_ms": round((resolved-start)/1e6, 3),
            "pre_spawn_ms": round((spawn-resolved)/1e6, 3),
            "supervisor_ms": round((prepared-spawn)/1e6, 3),
            "request_to_metal_ms": round((prepared-start)/1e6 + session_ms["metal.presented"], 3)}


def public_sample(directory):
    row = sample(directory)
    events = list(map(json.loads, (directory / "activation.jsonl").read_text().splitlines()))
    names = [e["event"] for e in events]
    scan, = re.findall(
        r"Finished scanning system apps\. Time: (\d+) ms, packageCount: (\d+) , timePerPackage: \d+ , cached: (\d+)",
        (directory / "managed.stderr").read_text(errors="replace"))
    preview = (directory / "preview.stdout").read_text()
    timings = installed_start(events, row["host_ms"])
    if "package.preflight.ready" in names or "package.binder.acquired" in names:
        timings["preflight_from_managed_ms"] = preflight(
            events, dispatch="storage.dispatch.available" in names, unlock="user.unlock.observed" in names,
            coupled="core.visual.dispatch" in names, binder="package.binder.acquired" in names,
            offers="package.offers.observed" in names)
    for key in ("renderer_prepare_ms", "window_hidden_ms", "window_prepare_ms", "first_frame_ms"):
        values = re.findall(rf"^{key}=([0-9.]+)$", preview, re.M)
        if values or key in ("window_prepare_ms", "first_frame_ms"):
            value, = values
            timings[key] = round(float(value), 3)
    return dict(batch=directory.parents[1].name.split("-")[-1], session=directory.name,
                ms=row["host_ms"], resources=row["resources"],
                directories=[k for k in names if k.startswith("platform.directories")],
                scan_ms=int(scan[0]), system_count=int(scan[1]), cached=int(scan[2]),
                phases=[m for m in row["main_thread_ms"] if m[0] in
                        ("StartServices", "create package manager", "StartPackageManagerService")],
                **timings)


def cohort(root, public=False):
    if not re.fullmatch(r"\d{8}-\d{6}-[a-f0-9]{10}", root.name):
        raise ValueError("expected an archived M06 batch")
    for case in (("public",) if public else CASES):
        directory, = (root / ("v6-" + case)).glob("activity-*")
        if directory.is_symlink() or not re.fullmatch(r"activity-[a-f0-9]{32}",directory.name):
            raise ValueError("ambiguous session")
        yield public_sample(directory) if public else dict(batch=root.name, case=case, **sample(directory))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("batch", type=Path)
    parser.add_argument("--public", action="store_true", help="profile only the installed Counter")
    args = parser.parse_args()
    data = list(cohort(args.batch, args.public))
    for row in data:
        print(json.dumps(row, separators=(",",":")))
