"""Sequential hosted M06 controls. Never substitute a reference screenshot."""
from concurrent.futures import Future, ThreadPoolExecutor
import argparse
import ctypes
import shutil
import json
import os
from pathlib import Path
import re
import signal
import struct
import subprocess
import sys
import time
import uuid

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests/support"))
import suite_store
from batch import Blocked, Case, run
from visual_content import check
from visual_frames import audit, layout_sequence
from visual_ownership import verify as verify_ownership
from visual_metrics import require_cleanup, summarize, verify_owner

WORK = ROOT / "target/differential"


LAYOUT_ACTIONS = [0, 3] + ([0] + [2] * 11 + [1]) * 2


class LayoutFocusInterrupted(RuntimeError):
    """The observed sequence still fails. Preserve the environmental cause."""


def initial_layout(resizes):
    """The fixture's first window is taller than wide at the app's whole width
    (1200x1920 at 0.9), and shorter than the whole extent."""
    (first, _), (last, _) = resizes[0], resizes[-1]
    (w, h), (whole_w, whole_h) = (tuple(map(int, s.split("x"))) for s in (first, last))
    return w == whole_w and w < h < whole_h


def check_drag_interruption(pointer, trace):
    # A focus change elsewhere is insufficient: require a gesture prefix, a
    # real Android CANCEL and an explicit withheld move in the AppKit delegate.
    if (len(pointer) > 3 and pointer[-1] == 3 and pointer[:-1] == LAYOUT_ACTIONS[:len(pointer)-1]
            and re.search(r"^layout drag withheld without focus step=[1-9]\d*$", trace, re.M)
            and "window focus lost" in trace):
        raise LayoutFocusInterrupted("focus lost during Layout drag, Android cancelled input")


def require_loss(log, metrics, trace, managed, name="counter"):
    rows = list(map(json.loads, (log / "activation.jsonl").read_text().splitlines()))
    pid, = metrics["activity_pids"]
    order = ["visual.fault.requested", "visual.guest.lost", "core.visual.lost", "package.drained", "session.stop.requested",
             "worker.activity-probe.already_exited.reaped", "session.readiness.withdrawn"]
    events = [r for r in rows if r["event"] in order]
    if ([r["event"] for r in events] != order or rows[-1] != events[-1]
            or any(events[i].get("pid") != pid for i in (0, 1, 2, 5))
            or events[5].get("returncode") != -9
            or managed.splitlines().count("headless: visual input withdrawn before finish") != 1
            or managed.splitlines().count("headless: package queue drained") != 1 or metrics["unmatched"]
            or metrics["started"] != metrics["reaped"]
            or any(".kill_requested." in r["event"] and not r["event"].startswith("worker.preview.")
                   for r in rows)
            or "visual: finish accepted" in managed or "visual.preview.closed" in [r["event"] for r in rows]
            or "readiness withdrawn=false" not in (log / "reader.stdout").read_text()):
        raise RuntimeError("unverified guest loss or incomplete revocation")
    actions = re.findall(r"^visual: input finished pid=(\d+) action=(\d+)", managed, re.M)
    expected = LAYOUT_ACTIONS if name == "layout" else [0, 1] * 3
    if actions != [(str(pid), str(action)) for action in expected]:
        if name == "layout" and all(owner == str(pid) for owner, _ in actions):
            check_drag_interruption([int(action) for _, action in actions], trace)
        raise RuntimeError("missing input before loss")
    window, = re.findall(r"^window=([1-9]\d*) source=APK ", trace, re.M)
    return int(window), pid


def exercise(path, name, volume, ready=None, lose=False, *, early_close=False, keyboard=False):
    cg = ctypes.CDLL("/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics")
    display = cg.CGMainDisplayID()
    if not display or not cg.CGDisplayIsActive(display) or cg.CGDisplayIsAsleep(display):
        raise Blocked("display macOS indisponível para apresentação")
    if shutil.disk_usage(WORK).free < 2 * 1024**3:
        raise Blocked("reserva de armazenamento")
    path.mkdir()
    env = {k: v for k, v in os.environ.items() if not k.startswith("AETHER_LAB_")}
    env["AETHER_LAB_DRAWABLE"] = "1"
    if early_close:
        if name != "hello" or ready or lose:
            raise ValueError("early close requires standalone Hello")
        env["AETHER_LAB_EARLY_CLOSE"] = "1"
    if lose:
        env["AETHER_LAB_LOSE_GUEST"] = "1"
        env["AETHER_LAB_PAIR"] = "B"
    if name == "input":
        env["AETHER_LAB_KEY_SEQUENCE"] = "input.apk" if keyboard else "selection"
    if name == "counter":
        env["AETHER_LAB_PAIR"] = "A" if ready else "B"
    apk = ROOT / "essentials/probes/visual/ref-m05-close4" / (name + ".apk")
    command = [ROOT / "target/release/aether", "activity", "run", volume, apk, "--hold", "150" if ready else "12" if name in ("layout", "input") else "7"]
    start = time.monotonic()
    shots = []
    summary = {"name": name, "volume": volume, "captures": shots}
    with (path / "stdout.log").open("wb") as out, (path / "stderr.log").open("wb") as err:
        proc = subprocess.Popen(command, cwd=ROOT, env=env, stdout=out, stderr=err, start_new_session=True)
        try:
            log = None
            first = None
            while proc.poll() is None:
                now = time.monotonic()
                if now - start > (330 if ready else 210) or (first and now - first > (180 if ready else 40)):
                    raise TimeoutError(name)
                if not log:
                    m = re.search(r"^evidência (.+)$", (path / "stdout.log").read_text(), re.M)
                    if m:
                        log = Path(m[1])
                        if log.parent != WORK or not re.fullmatch("activity-[a-f0-9]{32}", log.name):
                            raise ValueError(log)
                        summary["session"] = log.name
                if log and (log / "preview.stdout").exists():
                    trace = (log / "preview.stdout").read_text()
                    window = re.search(r"^window=(\d+) source=APK ", trace, re.M)
                    if window and "presented=" in trace:
                        if not first:
                            first = now
                            summary["first_observed_s"] = round(now - start, 3)
                        if ready and not ready.done() and "drawable evidence=before " in trace:
                            ready.set_result((log, first))
                time.sleep(.1 if log and (log / "preview.stdout").exists() else .35)
            if log and (log / "preview.stdout").is_file():
                summary["metrics"] = summarize(log)
            if proc.returncode != (5 if lose else 0) or not log:
                raise RuntimeError(f"{name} exit {proc.returncode}")
            trace = (log / "preview.stdout").read_text()
            summary["focus_interruptions"] = [
                line for line in trace.splitlines() if line.startswith((
                    "layout drag withheld without focus", "layout live paused", "selection focus timeout",
                    "pair lost focus before click", "pair focus timed out",
                ))
            ]
            events = (log / "managed.stdout").read_text(errors="replace")
            if lose:
                errors = (path / "stderr.log").read_text().splitlines()
                if errors[-3:] != ["RuntimeError: visual guest lost before finish",
                                   "cached application lost before session shutdown",
                                   "visual guest exited before shutdown"]:
                    raise RuntimeError("unexpected failure before fault")
                owner = require_loss(log, summary["metrics"], trace, events, name)
                summary["negative_control"] = "guest lost, readiness withdrawn"
            else:
                require_cleanup(summary["metrics"])
                owner = verify_owner(summary["metrics"], trace, events)
            summary["window"], summary["activity_pid"] = owner
            pointer = [int(n) for n in re.findall(r"^visual: input finished pid=\d+ action=([0-3]) ", events, re.M)]
            summary["pointer_actions"] = pointer
            if name == "counter" and pointer != [0, 1] * 3:
                raise RuntimeError("unexpected Counter click sequence")
            if name == "layout" and (pointer != LAYOUT_ACTIONS or "layout scroll complete" not in trace):
                check_drag_interruption(pointer, trace)
                raise RuntimeError("unexpected Layout drag sequence")
            if keyboard:
                actions = [int(n) for n in re.findall(r"^visual: input finished pid=\d+ action=(\d+)", events, re.M)]
                if name != "input" or actions != [0, 1] * 2 + [4, 5] * 12:
                    raise RuntimeError("unexpected keyboard sequence")
                summary["keyboard"] = True
            if name == "input" and not keyboard and pointer != [0, 1] * 3:
                raise RuntimeError("unexpected Input selection sequence")
            if name == "layout":
                points = [(int(x), int(y)) for x, y in re.findall(
                    r"^visual: input finished pid=\d+ action=[0-3] x=(\d+) y=(\d+)$", events, re.M)]
                if (len(points) != len(pointer) or points[0] != points[1]
                        or any(abs(x - 540) > 1 for x, _ in points)
                        or abs(points[0][1] - 540) > 2
                        or abs(points[2][1] - 1872) > 2 or abs(points[14][1] - 336) > 2
                        or points[2:] != points[2:15] * 2):
                    raise RuntimeError("unexpected coordinates across square and portrait")
                summary["points"] = points
            summary["ended_at"] = time.monotonic()
            summary["first_at"] = first
            summary["receipts"] = len(re.findall(r"^presented=", trace, re.M))
            if not summary["receipts"] or (not lose and not trace.endswith("revoked\n")):
                raise RuntimeError("missing receipts or revocation")
            for label in ("first", "close"):
                image = log / f"drawable-{label}.png"
                match = re.search(rf"^drawable evidence={label} frame=(\d+)$", trace, re.M)
                if image.is_file() and match and f"presented={match[1]} " in trace:
                    shots.append({"path": image.name, "frame": int(match[1])})
            if early_close:
                before, marker, after = trace.partition("presented=")
                if (not marker or before.count("fixture early close request\n") != 2
                        or before.count("close deferred until first receipt\n") != 1
                        or "close sent" in before or after.count("close sent\n") != 1
                        or pointer):
                    raise RuntimeError("early close was not coalesced across the first receipt")
                summary["early_close"] = "two requests, one finish after presentation"
            if ready:
                if not (log / "drawable-before.png").is_file() or trace.count("window focus acquired") < 2:
                    raise RuntimeError("missing intermediate evidence or focus recovery")
            if name == "layout" and ("layout resized=" not in trace or summary["receipts"] < 2):
                raise RuntimeError("missing resize or scroll update")
            if len(shots) != 2:
                raise RuntimeError("incomplete visual evidence")
            check(path, log, name, ready is not None, keyboard=keyboard)
            summary["frame_history"] = audit(log, name, summary["activity_pid"])
            history = summary["frame_history"]
            if name == "layout":
                initial, receipt, rest = trace.partition("presented=")
                if (not receipt or "layout initial resize queued" not in initial
                        or "resize requested=" in initial
                        or not history["resizes"] or not initial_layout(history["resizes"])
                        or f"resize requested={history['resizes'][0][0]}" not in rest.partition("layout live begin")[0]):
                    raise RuntimeError("initial resize was lost or sent before the first receipt")
                live = trace.partition("layout live begin\n")[2].partition("layout live end\n")
                if not live[1] or "resize presented=" not in live[0]:
                    raise RuntimeError("layout changed only after resize ended")
                history["during_resize"] = live[0].count("resize presented=")
                for size, number in history["resizes"][-3:]:
                    pending = f"layout covered={size} awaiting receipt"
                    shown = f"resize presented={size} frame={number}"
                    if pending not in trace.partition(shown)[0] or shown not in trace:
                        raise RuntimeError("missing protected live resize before receipt")
                    image = log / f"drawable-size-{size}.png"
                    with image.open("rb") as stream:
                        header = stream.read(24)
                    if (header[:8] != b"\x89PNG\r\n\x1a\n" or struct.unpack(">II",header[16:24]) != tuple(map(int,size.split("x")))
                            or f"drawable evidence=size-{size} frame={number}\n" not in trace):
                        raise RuntimeError("unconfirmed resize capture")
            if name == "layout" and not layout_sequence(history["resizes"]):
                raise RuntimeError("missing square, landscape or portrait layout")
            if name == "input" and not keyboard and (not history["panel_frames"] or history["auxiliary_queued_unpresented"]
                                    or not (log / "drawable-panel.png").is_file()):
                raise RuntimeError("selection panel missing or incomplete")
            if name == "input" and not keyboard:
                delta, = re.findall(r"^panel changed=([1-9]\d*) outside=0 bounds=\d+,\d+,\d+,\d+$", trace, re.M)
                history["panel_changed_pixels"] = int(delta)
                if not re.search(r"^panel receipt=\d+ alpha=0\.0 time=", trace, re.M):
                    raise RuntimeError("selection panel never withdrawn")
            if (log / "activity-probe.stdout").read_text().splitlines().count(
                    "window: requested keep-screen-on for presented Activity") != 1:
                raise RuntimeError("missing or repeated visible-window request")
            summary["ownership"] = verify_ownership(log, trace, summary, lose)
            summary["content"] = "verified"
        finally:
            if proc.poll() is None:
                os.killpg(proc.pid, signal.SIGTERM)
                try:
                    proc.wait(timeout=10)
                except subprocess.TimeoutExpired:
                    os.killpg(proc.pid, signal.SIGKILL)
                    proc.wait(timeout=5)
            summary.update(exit=proc.returncode, elapsed_s=round(time.monotonic()-start, 3))
            (path / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")


def pair(path, left, right, lose=False):
    path.mkdir()
    # Compare privately. Never persist an environment credential in a report.
    def identities():
        ids = [(WORK / volume / "identity").read_bytes() for volume in (left, right)]
        if any(len(value) != 16 for value in ids) or ids[0] == ids[1]:
            raise ValueError("pair requires independent installations")
        return ids
    original = identities()
    ready = Future()
    with ThreadPoolExecutor(max_workers=1) as pool:
        window = pool.submit(exercise, path / left, "counter", left, ready)
        while not ready.done():
            if window.done():
                window.result()
                raise RuntimeError("first presenter ended")
            time.sleep(.1)
        folder, first = ready.result()
        try:
            exercise(path / right, right.split("-")[1], right, lose=lose)
            if lose and right.split("-")[1] == "layout":
                # Cross the observed Android screen-off deadline with no
                # synthetic touch or keepalive before recovering focus.
                delay = first + 66 - time.monotonic()
                if delay > 0:
                    time.sleep(delay)
        finally:
            (folder / "peer-ended").touch(exist_ok=False)
        window.result()
    if identities() != original:
        raise ValueError("installation changed during overlap")
    a, b = [json.loads((path / v / "summary.json").read_text()) for v in (left, right)]
    if not (a["first_at"] < b["first_at"] < b["ended_at"] < a["ended_at"] - 5):
        raise RuntimeError("no overlap or independent recovery interval")
    for key in ("session", "window", "activity_pid"):
        if a[key] == b[key]:
            raise RuntimeError(f"overlapping instances reused {key}")
    traces = [(WORK / item["session"] / "preview.stdout").read_text() for item in (a, b)]
    prefix, marker, suffix = traces[0].partition("pair peer ended\n")
    if not marker or prefix.count("pair click dispatched") != 2 or not re.search(
            r"pair focus confirmed\n(?:.*\n)*?pair click dispatched remaining=0\n", suffix):
        raise RuntimeError("unconfirmed focus or click after peer shutdown")
    before = int(re.search(r"drawable evidence=before frame=(\d+)", traces[0])[1])
    if before >= a["captures"][-1]["frame"]:
        raise RuntimeError("no frame after reacquisition")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--early-close", action="store_true")
    parser.add_argument("--pair", action="store_true")
    parser.add_argument("--lose-guest", action="store_true")
    parser.add_argument("volumes", nargs="+")
    cases = []
    options = parser.parse_args()
    if options.early_close and (options.pair or len(options.volumes) != 1
                                or not options.volumes[0].startswith("m06-hello-")):
        parser.error("--early-close requires a single Hello installation")
    for volume in options.volumes:
        match = re.fullmatch(r"m06-(hello|counter|input|layout)-[0-9a-f]{10}", volume)
        if not match:
            parser.error("expected m06-<fixture>-<generation>")
        name = match[1]
        if options.early_close:
            cases.append([Case("early-close-" + volume, "M06 › Fechamento",
                               "Hello · fechar antes da primeira apresentação",
                               lambda p, v=volume: exercise(p, "hello", v, early_close=True))])
        else:
            cases.append([Case(volume, "M06", name + " · apresentação e retirada",
                               lambda p, n=name, v=volume: exercise(p, n, v))])
    if options.lose_guest and (not options.pair or not options.volumes[-1].startswith(("m06-counter-", "m06-layout-"))):
        parser.error("--lose-guest requires Counter followed by Counter or Layout")
    if options.pair:
        volumes = options.volumes
        if len(set(volumes)) != 2 or len(volumes) != 2 or not volumes[0].startswith("m06-counter-"):
            parser.error("require Counter then a different installation")
        title = "Perda do segundo processo e retomada" if options.lose_guest else "Sobreposição e retomada"
        cases = [[Case("pair", "M06", title, lambda p: pair(p, *volumes, lose=options.lose_guest))]]
    sys.exit(run(cases, suite_store.destination(WORK, "m06", uuid.uuid4().hex[:10]), workers=1))
