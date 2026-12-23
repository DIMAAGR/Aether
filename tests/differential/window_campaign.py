"""AET-142: resize, scroll, text and focus of real QuickCore windows, driven by the presenter's own script.

window_campaign.py [case...]   Needs the counter-audit build and an unlocked Mac nobody is using.
"""
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time
import uuid

from compat_sources import ROOT, SDK, checked
sys.path[:0] = [str(ROOT / "tests/support"), str(ROOT / "tasks/evidencias/172")]
import suite_store
from batch import Case, run
from container_campaign import home
from idle import window

CLI = Path(os.environ.get("AETHER_CAMPAIGN_CLI") or ROOT / "target/release/aether")
APKS = ROOT / "essentials/probes/visual/ref-m05-close4"
FATAL = re.compile(r"SIGABRT|Fatal signal|FATAL EXCEPTION|JNI DETECTED ERROR|Exception in thread")


def start(user, app, out, steps, package=None):
    script = out / f"{app}.script"
    script.write_text("\n".join([*steps, "close"]) + "\n")
    log = open(out / f"{app}.log", "w+", errors="replace")
    child = subprocess.Popen([CLI, "run", package or f"dev.aether.probes.{app}", "--regime", "quickcore", "--hold", "50", "-l"],
                             env=user.env | {"AETHER_APP_SCRIPT": str(script)}, stdin=subprocess.DEVNULL, stdout=log,
                             stderr=subprocess.STDOUT, cwd=ROOT)
    return child, log


def finish(child, log):
    code = child.wait(90)
    log.seek(0)
    text = log.read()
    found = re.search(r"activity-[0-9a-f]{32}", text)
    checked(found, text[-600:])
    logs = ROOT / "target/differential" / found[0]
    preview = (logs / "preview.stdout").read_text(errors="replace")
    errors = (logs / "preview.stderr").read_text(errors="replace")
    checked(code == 0, f"exit {code}: {preview[-500:]} {errors[-300:]}")
    guest = (logs / "activity-probe.stderr").read_text(errors="replace")
    checked(not FATAL.search(guest), f"fatal line in {logs.name}")
    return preview, logs


def solo(out, app, steps):
    with home(out) as user:
        user("install", "--yes", APKS / f"{app}.apk")
        with window(3, 900):
            return finish(*start(user, app, out, steps))


def sizes(preview, kind):
    return [tuple(map(int, m)) for m in re.findall(rf"^resize {kind}=(\d+)x(\d+)", preview, re.M)]


def digests(preview):
    return dict(re.findall(r"snapshot=(\S+) frame=\d+ sha256=([0-9a-f]{64})", preview))


# r1 shows the scrollbar of a list for 1.2 s when it opens and fades it in 0.25 s more.
OPEN = ["wait 2500"]


def scroll(out):
    """The scrolled list keeps its place through square, landscape and back, pixel by pixel."""
    preview, _ = solo(out, "layout", [
        *OPEN, "snapshot top", "wheel 540 1500 -900", "wait 1500", "snapshot before",
        "resize 1080 1080", "resize 1080 680", "resize 1080 2400", "wait 800", "snapshot after",
        "wheel 540 1500 3000", "wait 1500", "snapshot home"])
    seen = digests(preview)
    checked(seen["before"] != seen["top"], "the list did not scroll")
    checked(seen["after"] == seen["before"], "the list lost its place")
    checked(seen["home"] == seen["top"], "the list did not come back")
    shown = sizes(preview, "presented")
    checked(shown[-3:] == [(1080, 1080), (1080, 680), (1080, 2400)], f"presented {shown}")


def burst(out):
    """While the app draws one size, only the newest waiting size survives."""
    asked = [2000, 1700, 1400, 1100, 900, 1300, 1600, 1900, 2200, 2390]
    preview, _ = solo(out, "layout", [*OPEN, "snapshot first", *(f"stretch 1080 {h}" for h in asked),
                                      "wait 2500", "resize 1080 1200", "resize 1080 2400", "wait 800",
                                      "snapshot last"])
    sent, shown = sizes(preview, "requested"), sizes(preview, "presented")
    (out / "sizes.json").write_text(json.dumps({"window": asked, "requested": sent, "presented": shown}))
    # The two resizes that close the script are sent as well.
    checked(len(sent) - 2 < len(asked), f"every size was sent: {sent}")
    checked(asked[-1] in [h for _, h in sent] and asked[-1] in [h for _, h in shown], f"newest size lost: {sent}")
    checked(shown and shown[-1] == (1080, 2400), f"presented {shown}")
    seen = digests(preview)
    checked(seen["first"] == seen["last"], "the window did not come back to its first picture")


def pixels(logs, name, out):
    png, = logs.glob(f"*-{name}.png")
    bmp = out / f"{logs.name[9:17]}-{name}.bmp"
    subprocess.run(["sips", "-s", "format", "bmp", png, "--out", bmp], check=True, capture_output=True)
    data = bmp.read_bytes()
    start, width, height, bits = (int.from_bytes(data[a:b], "little", signed=True)
                                  for a, b in ((10, 14), (18, 22), (22, 26), (28, 30)))
    step = bits // 8
    pitch = (width * step + 3) & ~3
    return width, [data[start + y * pitch:start + y * pitch + width * step] for y in range(abs(height))], step


def same_text(one, other):
    """Equal but for the caret, a bar a few pixels wide that blinks."""
    (width, rows, step), (other_width, other_rows, _) = one, other
    if width != other_width or len(rows) != len(other_rows):
        return False
    columns = {i // step for a, b in zip(rows, other_rows) if a != b for i in range(len(a)) if a[i] != b[i]}
    return not columns or max(columns) - min(columns) < 12


TYPE = ["wait 1500", "tap 540 1290", "wait 700"]


def control(out):
    """`abcdef` and `abc` typed in a window nobody disturbs."""
    _, logs = solo(out / "control", "input", [*TYPE, "type abc", "wait 700", "snapshot abc", "type def", "wait 700",
                                              "snapshot abcdef"])
    three, six = (pixels(logs, name, out) for name in ("abc", "abcdef"))
    checked(not same_text(three, six), "the comparison does not see the text")
    return three, six


def text(out):
    """Text typed before a resize, a hidden app and a minimized window is still there, once."""
    out.mkdir()
    three, six = control(out)
    _, logs = solo(out / "changed", "input", [
        *TYPE, "type abc", "resize 1080 1080", "resize 1080 680", "resize 1080 2400", "wait 800", "snapshot back",
        "blur 1500", "minimize 1500", "type def", "wait 700", "snapshot typed"])
    checked(same_text(pixels(logs, "back", out), three), "text changed by the resize")
    checked(same_text(pixels(logs, "typed", out), six), "text changed by the focus")


def pair(out):
    """Two apps open at once. Each one gets only its own keys and scroll while the focus moves between them."""
    out.mkdir()
    _, six = control(out)
    with home(out / "pair") as user:
        for app in ("input", "layout"):
            user("install", "--yes", APKS / f"{app}.apk")
        with window(3, 900):
            layout = start(user, "layout", out / "pair", [
                *OPEN, "snapshot top", "front 8000", "snapshot still", "wheel 540 1500 -900", "wait 1500",
                "snapshot moved"])
            time.sleep(4)
            field = start(user, "input", out / "pair", [
                *TYPE, "type abc", "front 9000", "type def", "wait 700", "snapshot typed"])
            listed, typed = finish(*layout), finish(*field)
    seen = digests(listed[0])
    checked(seen["top"] == seen["still"], "typing in the other window changed the list")
    checked(seen["top"] != seen["moved"], "the list did not scroll beside the other window")
    checked(same_text(pixels(typed[1], "typed", out), six), "the text field got something else")


if __name__ == "__main__":
    root = suite_store.destination(ROOT / "target/differential", "aet142", uuid.uuid4().hex[:10])
    plan = [[Case(label, "AET-142", title, action)] for label, title, action in (
        ("scroll", "Rolagem preservada por quadrado, paisagem e retorno", scroll),
        ("burst", "Só a geometria mais nova espera", burst),
        ("text", "Texto preservado ao redimensionar e trocar de foco", text),
        ("pair", "Input e Layout lado a lado sem trocar eventos", pair))
        if not sys.argv[1:] or label in sys.argv[1:]]
    sys.exit(run(plan, root, workers=1))
