"""Join presenter receipts, OCR strips, Android deliveries and QuickCore ownership."""
import argparse
import hashlib
import json
from pathlib import Path
import re

from visual_metrics import require_cleanup, summarize, verify_owner

PACKAGE = "dev.aether.probes.counter"
COMPONENT = PACKAGE + "/dev.aether.visualprobes.CounterActivity"
FLOW = ["core.visual.planned", "core.visual.dispatch", "activity.authorized",
        "core.visual.attached", "core.visual.finish", "core.visual.destroyed",
        "visual.preview.closed", "session.stop.requested", "session.readiness.withdrawn"]


def require(condition, message):
    if not condition:
        raise ValueError(message)


def numbers(line, fields):
    values = line.split()[1:]
    require([pair.partition("=")[0] for pair in values] == fields.split(), line)
    return {name: int(value) for name, value in (pair.split("=") for pair in values)}


def calibration(trace):
    """AET-152: the presenter's click target and its Mach/guest clock pair.

    Absent in older evidence, which always used two clicks."""
    lines = [s for s in trace.splitlines() if s.startswith("clock ")]
    schedules = [s for s in trace.splitlines() if s.startswith("counter delays_ms=")]
    require(len(lines) <= 1, "repeated clock calibration")
    require(len(schedules) <= 1 and (not schedules or bool(lines)), "invalid delay schedule record")
    if not lines:
        return dict(target=2)
    c = numbers(lines[0], "mach_ns monotonic_ns spread_ns target gap_low_ms gap_high_ms")
    require(2 <= c["target"] <= 200 and 0 <= c["gap_low_ms"] <= c["gap_high_ms"] <= 2000
            and 0 <= c["spread_ns"] < 1_000_000, "invalid clock calibration")
    # Guest CLOCK_MONOTONIC = Mach uptime + offset. A closing pair, when
    # present, lets the reader interpolate the drift between the two.
    result = dict(c, offset_ns=c["monotonic_ns"] - c["mach_ns"])
    if schedules:
        schedule = schedules[0].removeprefix("counter delays_ms=")
        require(re.fullmatch(r"[0-9]+(?:,[0-9]+)*", schedule), "invalid delay schedule")
        delays = list(map(int, schedule.split(",")))
        require(len(delays) == c["target"]
                and all(c["gap_low_ms"] <= delay <= c["gap_high_ms"] for delay in delays),
                "invalid delay schedule bounds")
        result["delays_ms"] = delays
    ends = [s for s in trace.splitlines() if s.startswith("clock_end ")]
    require(len(ends) <= 1, "repeated closing calibration")
    if ends:
        e = numbers(ends[0], "mach_ns monotonic_ns spread_ns")
        require(e["mach_ns"] > c["mach_ns"] and 0 <= e["spread_ns"] < 1_000_000, "invalid closing calibration")
        result["end"] = dict(e, offset_ns=e["monotonic_ns"] - e["mach_ns"])
    return result


def guest_clock(clock):
    """Map Mach uptime ns to guest CLOCK_MONOTONIC ns."""
    start, offset = clock["mach_ns"], clock["offset_ns"]
    if "end" not in clock:
        return lambda mach: mach + offset
    slope = (clock["end"]["offset_ns"] - offset) / (clock["end"]["mach_ns"] - start)
    return lambda mach: mach + offset + round((mach - start) * slope)


def replay(log, trace, target=2):
    frames, counts, clicks = {}, [], []
    focused = closed = False
    pointers = []
    last_time = 0
    acknowledged = 0
    for line in trace.splitlines():
        if line == "window focus acquired":
            focused = True
        elif line == "window focus lost":
            require(not counts or len(counts) == target + 1, "focus lost during gestures")
            focused = False
        elif line.startswith("frame "):
            f = numbers(line, "id received_ns submit_ns presented_ns receipt_ns")
            require(f["id"] > acknowledged and next(reversed(frames), 0) == acknowledged
                    and 0 < f["received_ns"] <= f["submit_ns"] <= f["presented_ns"] <= f["receipt_ns"],
                    "invalid Metal frame")
            frames[f["id"]] = f
        elif line.startswith("presented="):
            match = re.fullmatch(r"presented=(\d+) time=([\d.]+)", line)
            require(match and int(match[1]) == next(reversed(frames), None)
                    and int(match[1]) > acknowledged, "missing or stale receipt")
            acknowledged = int(match[1])
            require(frames[acknowledged]["presented_ns"] == int(float(match[2])*1e9),
                    "inconsistent presentation timestamp")
        elif line.startswith("pointer "):
            p = numbers(line, "id action received_ns mapped_ns sent_ns")
            require(focused and not closed and 1 <= len(counts) <= target and p["id"] == len(counts)
                    and len(pointers) < 2 and p["action"] == len(pointers)
                    and last_time <= p["received_ns"] <= p["mapped_ns"] <= p["sent_ns"],
                    "premature, reordered or unfocused gesture")
            pointers.append(p)
            last_time = p["sent_ns"]
        elif line.startswith("counter value="):
            body, _, suffix = line.partition(" sha256=")
            c = numbers(body, "value frame begin_ns ocr_ns verified_ns")
            digest, _, text = suffix.partition(" text=")
            value = c["value"]
            require(value == len(counts) <= target and (text == f"Count:{value}" or (value == 0 and text == "Count:O"))
                    and len(pointers) == (2 if value else 0), "unexpected visual transition")
            require(acknowledged and c["frame"] == acknowledged == next(reversed(frames)), "unconfirmed drawable")
            frame = frames[acknowledged]
            require(last_time < frame["presented_ns"] <= frame["receipt_ns"] <= c["begin_ns"]
                    and 0 <= c["ocr_ns"] <= c["verified_ns"] - c["begin_ns"], "invalid visual chronology")
            png = Path("clicks") / f"count-{value}.png"
            require(hashlib.sha256((log / png).read_bytes()).hexdigest() == digest
                    and all(row["sha256"] != digest for row in counts), "stale or altered evidence")
            counts.append(dict(c, sha256=digest, text=text, png=str(png)))
            if value:
                down, up = pointers
                clicks.append(dict(id=value, down=down, up=up, frame=frame,
                                   down_to_present_ns=frame["presented_ns"] - down["received_ns"],
                                   up_to_present_ns=frame["presented_ns"] - up["received_ns"],
                                   up_to_receipt_ns=frame["receipt_ns"] - up["received_ns"]))
                pointers = []
            last_time = c["verified_ns"]
        elif line == "close sent":
            require(not closed and len(counts) == target + 1, "invalid close")
            closed = True
        elif line.startswith(("counter failure", "resize ")):
            raise ValueError(line)
    require(closed and acknowledged == next(reversed(frames), None), "incomplete presentation")
    return dict(clicks=clicks, counts=counts, frames=list(frames.values()))


def join_relay(result, output):
    sessions = [Path(line.split(" ", 1)[1]).name for line in output.splitlines() if line.startswith("evidência ")]
    require(sessions == [result["session"]], "relay from another session")
    rows = [numbers(line, "id action pid tid begin_ns forwarded_ns cpu_ns")
            for line in output.splitlines() if line.startswith("relay ")]
    require(len(rows) == 2*len(result["clicks"]) and len({(r["pid"], r["tid"]) for r in rows}) == 1,
            "ambiguous relay")
    previous = 0
    for i, row in enumerate(rows):
        click = result["clicks"][i//2]
        pointer = click["up" if i % 2 else "down"]
        require(row["id"] == click["id"] and row["action"] == pointer["action"]
                and row["pid"] > 0 and row["tid"] > 0 and row["cpu_ns"] >= 0
                and previous <= row["begin_ns"] <= row["forwarded_ns"] <= click["frame"]["received_ns"]
                and pointer["mapped_ns"] <= row["begin_ns"], "invalid gesture relay")
        pointer["relay"] = row
        previous = row["forwarded_ns"]


def scene(result, authority):
    pid = result["pid"]
    visible = re.findall(r"^surfaceflinger: visible package=(\S+) pid=(\d+) layer=(\d+) frame=(\d+)$",
                         authority, re.M)
    require(visible and len({v[2] for v in visible}) == 1, "ambiguous layer")
    layer = visible[0][2]
    require(visible == [(PACKAGE, str(pid), layer, str(f["id"])) for f in result["frames"]],
            "inconsistent presentation owner")
    require(re.search(rf"^surfaceflinger: acknowledged update=\d+ listener=\d+ layer={layer} owner={pid} "
                      r"config=0 hidden=false region=\[0, 0, 1080, 2400\]$", authority, re.M)
            and "surfaceflinger: submitted focus to inputflinger" in authority
            and "surfaceflinger: input refused" not in authority, "scene or focus not admitted")
    result["layer"] = int(layer)
    for count in result["counts"]:
        frame = count["frame"]
        buffers = re.findall(rf"^surfaceflinger: queued layer={layer} number={frame} id=(\d+)$", authority, re.M)
        require(len(buffers) == 1 and int(buffers[0]) >> 32 == pid, "foreign buffer")
        count["buffer"] = int(buffers[0])


def dispatches(text, pid, target=2):
    # System.nanoTime and Mach uptime have different origins. Use only
    # differences on the Java lane and correlate by owner, gesture and edge.
    fields = "received_ns authorized_ns created_ns injecting_ns finished_ns"
    rows = [numbers(s, "id action pid tid " + fields)
            for s in text.splitlines() if s.startswith("dispatch ")]
    require(len(rows) == 2*target and len({r["tid"] for r in rows}) == 1, "incomplete dispatch")
    last = 0
    for i, row in enumerate(rows):
        require((row["id"], row["action"], row["pid"]) == (1+i//2, i%2, pid)
                and row["tid"] > 0, "wrong dispatch owner or gesture")
        stamps = [row[k] for k in fields.split()]
        require(stamps == sorted(stamps) and stamps[0] >= last, "unordered dispatch")
        last = stamps[-1]
        row["durations_ns"] = dict(zip(("authorization", "motion", "lookup", "inject"),
                                      (b-a for a, b in zip(stamps, stamps[1:])), strict=True))
    return rows


def mutations(text, pid, target=2):
    rows = [numbers(line, "id pid before_ns after_ns draw_ns")
            for line in text.splitlines() if line.startswith("mutation ")]
    require(len(rows) == target, "missing Counter mutation")
    last = 0
    for index, row in enumerate(rows, 1):
        require(row["pid"] == pid and row["id"] == index and
                last < row["before_ns"] <= row["after_ns"] <= row["draw_ns"],
                "wrong mutation owner, sequence or draw")
        last = row["draw_ns"]
    return rows


def audit(log, relay=None, require_dispatch=False, require_text=False):
    metrics = summarize(log)
    require_cleanup(metrics)
    trace = (log / "preview.stdout").read_text()
    managed = (log / "managed.stdout").read_text()
    window, pid = verify_owner(metrics, trace, managed)
    installer = (log / "installer.stdout").read_text().splitlines()
    require(f"PackageManager resolved {COMPONENT} uid=10009" in installer
            and f"ActivityManager accepted {COMPONENT}" in installer, "wrong package or identity")
    events = (log / "activity-probe.stdout").read_text().splitlines()
    require([s for s in events if s.startswith("visual: ")] == [
        f"visual: {name} {PACKAGE}" for name in ("observing", "paused", "stopped", "destroyed finishing")],
        "incomplete Activity lifecycle")
    rows = [r for r in map(json.loads, (log / "activation.jsonl").read_text().splitlines()) if r["event"] in FLOW]
    require([r["event"] for r in rows] == FLOW and all(r.get("pid") == pid for r in rows[3:7]),
            "lost QuickCore owner")
    clock = calibration(trace)
    target = clock["target"]
    deliveries = [s for s in managed.splitlines() if s.startswith("visual: input finished")]
    require(len(deliveries) == 2*target, "expected every gesture completed")
    for action, line in zip([0, 1]*target, deliveries):
        m = re.fullmatch(rf"visual: input finished pid={pid} action={action} x=(\d+) y=(\d+)", line)
        require(m and abs(int(m[1])-540) <= 2 and abs(int(m[2])-1260) <= 2, "wrong gesture or target")
    result = dict(session=log.name, window=window, pid=pid, metrics=metrics, deliveries=deliveries,
                  clock=clock, **replay(log, trace, target))
    scene(result, (log / "authority.stderr").read_text())
    result["preparation_ms"] = {k: float(v) for k, v in re.findall(
        r"^(renderer_prepare|window_hidden|window_prepare)_ms=([\d.]+)$", trace, re.M)}
    if require_dispatch or any(s.startswith("dispatch ") for s in managed.splitlines()):
        result["dispatch"] = dispatches(managed, pid, target)
    if require_text:
        result["mutations"] = mutations((log / "activity-probe.stdout").read_text(), pid, target)
    if relay:
        join_relay(result, relay.read_text())
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--relay", type=Path, help="Raw stdout from the same run")
    parser.add_argument("--require-dispatch", action="store_true")
    parser.add_argument("--require-text", action="store_true")
    args = parser.parse_args()
    print(json.dumps(audit(args.directory, args.relay, args.require_dispatch, args.require_text), indent=2))
