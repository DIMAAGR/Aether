"""Correlate Android CPU Canvas buffer history and confirmed Metal receipts."""
import json
from visual_metrics import session_path
from pathlib import Path
import re
import sys


# The display of the session and the r1 CompatModePackages factors: an app's
# whole extent is the display at 1 or divided by one of them (AET-170).
DISPLAY = (1080, 2400)
FACTORS = (1, 0.9, 0.85, 0.8, 0.75, 0.7, 0.65, 0.6, 0.55, 0.5, 0.45, 0.4, 0.35, 0.3)
# A frame without a canvas line has the presenter's default extent, as the
# compositor's PRESENTER_DEFAULT.
PRESENTER_DEFAULT = "1200x2667"


def whole_extent(size):
    """True for the display seen at an r1 compatibility scale (1200x2667 at 0.9)."""
    w, h = map(int, size.split("x"))
    return any((w, h) == (int(DISPLAY[0] / f + 0.5), int(DISPLAY[1] / f + 0.5)) for f in FACTORS)


def layout_sequence(resizes):
    """The Layout fixture ends square, landscape and portrait at the app's whole width.

    The presenter fits each window inside the whole extent and rounds to ten
    pixels, so the numbers follow the scale: 1200x1200, 1200x750, 1200x2667
    at 0.9. The portrait is the whole extent itself.
    """
    sizes = [tuple(map(int, s.split("x"))) for s, _ in resizes[-3:]]
    if len(sizes) != 3 or not whole_extent(resizes[-1][0]):
        return False
    (w1, h1), (w2, h2), (w3, _) = sizes
    return w1 == h1 == w2 == w3 and 240 <= h2 < w2


def correlate(lines, trace, package, pid):
    queued, visible, confirmed, buffers = [], [], [], set()
    popups, owners, draws, auxiliary = set(), set(), set(), {}
    panel_serials, panel_previous = [], {}
    dimensions, groups, transitions = {}, {}, []
    superseders, dropped, early, released = {}, 0, 0, False
    # The first canvas is the app's whole extent; later ones are resizes.
    current_size = whole = None
    layer = previous = None
    for line in lines:
        if not line.startswith("surfaceflinger: "):
            continue
        if m := re.fullmatch(r'surfaceflinger: created layer "PopupWindow:[^"]+#(\d+)" parent=Some\(\d+\) flags=0x[0-9a-f]+ metadata=\d+', line):
            if package == "dev.aether.probes.input":
                popups.add(int(m[1]))
        elif m := re.match(r"surfaceflinger: acknowledged update=\d+ listener=\d+ layer=(\d+) owner=(-?\d+) ", line):
            if int(m[1]) in popups:
                if int(m[2]) != pid:
                    raise ValueError("foreign popup owner")
                owners.add(int(m[1]))
        elif m := re.fullmatch(r"surfaceflinger: drawing layer=(\d+) changes=\S+ producer=(\d+) bytes=Some\(\d+\) permitted=true", line):
            if int(m[1]) in popups and int(m[2]) == pid:
                draws.add(int(m[1]))
        elif m := re.fullmatch(r"surfaceflinger: evicted layer=(\d+) buffer=(\d+)", line):
            current, buffer = map(int, m.groups())
            if current != layer or buffer >> 32 != pid:
                raise ValueError("foreign eviction")
            matching, = [ids for ids in groups.values() if buffer in ids]
            matching.remove(buffer)
        elif m := re.fullmatch(r"surfaceflinger: canvas layer=(\d+) frame=(\d+) buffer=(\d+) extent=(\d+x\d+)", line):
            key = tuple(map(int, m.groups()[:3]))
            if key in dimensions:
                raise ValueError("duplicate canvas")
            dimensions[key] = m[4]
        elif m := re.fullmatch(r"surfaceflinger: dropped layer=(\d+) frame=(\d+) buffer=(\d+) superseded=(\d+)", line):
            # Android 15 Layer::setBuffer: only a frame behind the offered
            # front can be replaced, and only by the very next queued frame.
            current, frame, buffer, newer = map(int, m.groups())
            history = auxiliary.get(current) if current in popups else (queued if current == layer else None)
            front = 0 if current in popups else len(confirmed)
            if (history is None or (frame, buffer) not in history or newer <= frame
                    or superseders.get(current, newer) != newer
                    or history.index((frame, buffer)) <= front
                    or (current == layer and history.index((frame, buffer)) < len(visible))):
                raise ValueError("invalid superseded frame")
            history.remove((frame, buffer))
            superseders[current] = newer
            dropped += 1
        elif m := re.fullmatch(r"surfaceflinger: released layer=(\d+) frame=(\d+) buffer=(\d+) latched=(\d+)", line):
            # Android 15 Layer::releasePendingBuffer: the displayed buffer is
            # returned once, in the turn that latches its offered successor.
            current, frame, buffer, latched = map(int, m.groups())
            if (current != layer or released or previous != (buffer, frame)
                    or len(visible) != len(confirmed) + 1 or visible[-1] != latched):
                raise ValueError("invalid early release")
            released = True
            early += 1
        elif m := re.fullmatch(r"surfaceflinger: queued layer=(\d+) number=(\d+) id=(\d+)", line):
            current, frame, buffer = map(int, m.groups())
            if superseders.pop(current, frame) != frame:
                raise ValueError("superseded by a different frame")
            if current in popups:
                history = auxiliary.setdefault(current, [])
                if (not current or current == layer or current not in draws or buffer >> 32 != pid
                        or frame <= (history[-1][0] if history else panel_previous.get(current, (0, 0))[1]) or len(history) >= 3):
                    raise ValueError("invalid auxiliary queue")
                history.append((frame, buffer))
                draws.remove(current)
                continue
            if (current != (layer or current) or not current or buffer >> 32 != pid
                    or frame <= (queued[-1][0] if queued else 0)):
                raise ValueError("foreign or stale buffer")
            layer = current
            queued.append((frame, buffer))
            buffers.add(buffer)
            size = dimensions.get((current, frame, buffer), whole or PRESENTER_DEFAULT)
            if whole is None:
                if not whole_extent(size):
                    raise ValueError("first frame is not a whole extent")
                whole = size
            group = groups.setdefault(size, set())
            if any(buffer in ids for other, ids in groups.items() if other != size):
                raise ValueError("buffer changed dimensions")
            group.add(buffer)
            if len(group) > 3 or len(queued) - len(confirmed) > 3:
                raise ValueError("queue limit")
        elif m := re.fullmatch(r"surfaceflinger: panel presented layer=(\d+) frame=(\d+) buffer=(\d+) previous=(.+) serial=(\d+)", line):
            current, frame, buffer = map(int, m.groups()[:3])
            prior = panel_previous.get(current)
            if (not auxiliary.get(current) or auxiliary[current].pop(0) != (frame, buffer)
                    or m[4] != ("None" if prior is None else f"Some({prior})")
                    or int(m[5]) <= (panel_serials[-1] if panel_serials else 0)):
                raise ValueError("panel presentation or release mismatch")
            panel_serials.append(int(m[5]))
            panel_previous[current] = (buffer, frame)
        elif m := re.fullmatch(r"surfaceflinger: visible package=(\S+) pid=(\d+) layer=(\d+) frame=(\d+)", line):
            if (m[1] != package or int(m[2]) != pid or int(m[3]) != layer
                    or len(visible) != len(confirmed) or len(visible) >= len(queued)
                    or int(m[4]) != queued[len(visible)][0]):
                raise ValueError("foreign or out-of-order offer")
            visible.append(int(m[4]))
        elif m := re.fullmatch(r"surfaceflinger: presented layer=(\d+) frame=(\d+) buffer=(\d+) previous=(.+)", line):
            current, frame, buffer = map(int, m.groups()[:3])
            if (current != layer or len(visible) != len(confirmed) + 1
                    or (frame, buffer) != queued[len(confirmed)]
                    or m[4] != ("None" if previous is None else f"Some({previous})")):
                raise ValueError("presentation or release mismatch")
            confirmed.append(frame)
            previous = (buffer, frame)
            released = False
            size = dimensions.get((current, frame, buffer), whole)
            if current_size is None:
                current_size = size
            if size != current_size:
                transitions.append((size, str(frame)))
                current_size = size
    if superseders:
        raise ValueError("superseding frame never queued")
    receipts = [int(n) for n in re.findall(r"^presented=(\d+) time=[.\d]+$", trace, re.M)]
    if not receipts or receipts != confirmed or visible != confirmed or len(queued) != len(confirmed):
        raise ValueError("unmatched queue, offer or Metal receipt")
    if transitions != re.findall(r"^resize presented=(\d+x\d+) frame=(\d+)$", trace, re.M):
        raise ValueError("missing resized drawable")
    if auxiliary.keys() - owners:
        raise ValueError("unconfirmed popup owner")
    poses = [(int(s), float(a)) for s, a in re.findall(r"^panel receipt=(\d+) alpha=([.\d]+) time=[.\d]+$", trace, re.M)]
    if ([s for s, _ in poses] != list(range(1, len(poses)+1))
            or any(s > len(poses) or not 0 < poses[s-1][1] <= 1 for s in panel_serials)):
        raise ValueError("missing panel receipt")
    return dict(resizes=transitions, panel_frames=len(panel_serials), panel_updates=len(poses), auxiliary_queued_unpresented=sum(map(len, auxiliary.values())),
                layer=layer, buffers=len(buffers), frames=len(confirmed), previous=len(confirmed)-1,
                dropped=dropped, released=early)


def audit(log, name, pid):
    with (log / "authority.stderr").open(errors="replace") as stream:
        return correlate((line.rstrip() for line in stream), (log / "preview.stdout").read_text(),
                         "dev.aether.probes." + name, pid)


if __name__ == "__main__":
    for arg in sys.argv[1:]:
        for path in sorted(Path(arg).rglob("summary.json")):
            row = json.loads(path.read_text())
            if not re.fullmatch(r"activity-[0-9a-f]{32}", row["session"]):
                raise ValueError("unexpected generation")
            log = session_path(path, row["session"])
            print(json.dumps(dict(batch=Path(arg).name, session=log.name, app=row["name"],
                                  **audit(log, row["name"], row["activity_pid"]))))
