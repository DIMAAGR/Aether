"""Proof for current interactive sessions. Historical traces remain replayable separately."""
import re

from visual_frames import whole_extent


def focus_delivery(trace):
    """Verify the first Counter focus transaction and balanced subsequent submissions."""
    owner = acknowledged = linked = held = False
    delivered = 0
    for line in trace.splitlines():
        if line.startswith("surfaceflinger: bootFinished linked"):
            raise ValueError("unexpected boot coupling")
        if line == "surfaceflinger: accepted server input listener":
            if owner:
                raise ValueError("duplicate input owner")
            owner = True
        elif line == "surfaceflinger: linked window for acknowledged focus":
            if not acknowledged or linked:
                raise ValueError("invalid window watch")
            linked = True
        elif line.startswith("surfaceflinger: acknowledged update="):
            acknowledged = owner
        elif line == "surfaceflinger: acquired inputflinger for acknowledged focus":
            if not linked or held:
                raise ValueError("input before scene acknowledgement")
            held = True
        elif line == "surfaceflinger: submitted focus to inputflinger":
            if not held:
                raise ValueError("focus without input endpoint")
            delivered += 1
            held = False
        elif line.startswith("surfaceflinger: focus submission failed"):
            raise ValueError("input submission failure")
    if held or not delivered:
        raise ValueError("incomplete focus delivery")
    return delivered


def receipts(trace):
    pending = None
    count = 0
    for line in trace.splitlines():
        if m := re.fullmatch(r"metal completed frame=(\d+)", line):
            if pending is not None:
                raise ValueError("duplicate GPU completion")
            pending = int(m[1])
        elif m := re.match(r"^(presented=|panel receipt=)(\d+) ", line):
            expected = int(m[2]) + ((1 << 62) if m[1].startswith("panel") else 0)
            if not expected or pending != expected:
                raise ValueError("presentation without matching GPU completion")
            count += 1
            pending = None
    if pending is not None or not count:
        raise ValueError("incomplete GPU acknowledgement")
    return count


def generations(lines, pid, main, last, lost):
    extents, accepted, retired, queued, current = {}, {}, {}, set(), {}
    limit = None
    for line in lines:
        if m := re.fullmatch(r"surfaceflinger: canvas layer=(\d+) frame=(\d+) buffer=(\d+) extent=(\d+)x(\d+)", line):
            layer, frame, buffer, width, height = map(int, m.groups())
            # The first canvas is the app's whole extent (1200x2667 at 0.9,
            # AET-170) and bounds every later one.
            if limit is None:
                if not whole_extent(f"{width}x{height}"):
                    raise ValueError("first Canvas is not a whole extent")
                limit = (width, height)
            if (layer, frame) in extents or buffer >> 32 != pid or not (0 < width <= limit[0] and 0 < height <= limit[1]):
                raise ValueError("duplicate or foreign Canvas allocation")
            extents[layer, frame] = (buffer, width, height)
        elif m := re.fullmatch(r"surfaceflinger: accepted layer=(\d+) generation=(-?\d+) pid=(\d+) frame=(\d+) format=(\d+) stride=(\d+) acquire=NO_FENCE", line):
            layer, generation, owner, frame, fmt, stride = map(int, m.groups())
            key = layer, frame
            if (key not in extents or key in accepted or layer in retired or owner != pid
                    or current.setdefault(layer, generation) != generation
                    or stride != (extents[key][1] + 3) & ~3 or fmt != (2 if layer == main else 1)):
                raise ValueError("unbound layer, generation, stride or format")
            accepted[key] = generation
        elif m := re.fullmatch(r"surfaceflinger: queued layer=(\d+) number=(\d+) id=(\d+)", line):
            layer, frame, buffer = map(int, m.groups())
            key = layer, frame
            if key not in accepted or key in queued or layer in retired or extents[key][0] != buffer:
                raise ValueError("queue without matching admitted allocation")
            queued.add(key)
        elif m := re.fullmatch(r"surfaceflinger: retired layer=(\d+) generation=(-?\d+) last=(\d+) queued=(\d+) died=(true|false)", line):
            layer, generation, final, remaining = map(int, m.groups()[:4])
            if (layer in retired or current.get(layer) != generation
                    or layer == main and (final != last or remaining)):
                raise ValueError("retirement outside the active generation")
            retired[layer] = dict(last=final, pending=remaining, death=m[5] == "true")
    if (not current or main not in current or queued != accepted.keys() or queued != extents.keys()
            or (not lost and retired.keys() != current.keys())):
        raise ValueError("incomplete layer accounting")
    # Under injected death only process reaping proves release of the host rights.
    return dict(generations=current, retired=retired, allocations=len(queued),
                unobserved_retirements=sorted(current.keys() - retired.keys()))


def verify(log, trace, summary, lost):
    history = summary["frame_history"]
    last = int(re.findall(r"^presented=(\d+) ", trace, re.M)[-1])
    with (log / "authority.stderr").open(errors="replace") as stream:
        result = generations((line.rstrip() for line in stream), summary["activity_pid"],
                             history["layer"], last, lost)
    result["gpu_completions"] = receipts(trace)
    result["backing_scales"] = [float(n) for n in re.findall(r"^window backing scale=([.\d]+)$", trace, re.M)]
    if not result["backing_scales"] or min(result["backing_scales"]) <= 0:
        raise ValueError("missing backing scale")
    if not lost:
        package = "dev.aether.probes." + summary["name"]
        lifecycle = [line for line in (log / "activity-probe.stdout").read_text().splitlines()
                     if line.startswith("visual: ") and not line.startswith("visual: window layout ")]
        if lifecycle != [f"visual: {event} {package}" for event in
                         ("observing", "paused", "stopped", "destroyed finishing")]:
            raise ValueError("unconfirmed Activity shutdown")
    return result
