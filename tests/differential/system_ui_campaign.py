"""AET-142 and AET-185: full screen, proportions, Retina, toast and notification with the System UI Probe.

system_ui_campaign.py CLI [case...]   Needs the counter-audit build and an unlocked Mac nobody is using.
"""
from pathlib import Path
import re
import subprocess
import sys
import uuid

from compat_sources import ROOT, checked
sys.path[:0] = [str(ROOT / "tests/support"), str(ROOT / "tasks/evidencias/172")]
import container_campaign
import suite_store
import window_campaign
from batch import Case, run
from idle import window

NAME = "org.example.systemui"
RED, GREEN, BLUE, MAGENTA = (255, 0, 0), (0, 255, 0), (0, 0, 255), (255, 0, 255)


def probe(out, steps, allow=False):
    with container_campaign.home(out) as user:
        subprocess.run([ROOT / "tests/fixtures/system-ui-probe/build.sh", out], check=True, capture_output=True)
        user("install", "--yes", out / "systemui.apk")
        if allow:
            user("permission", "allow", NAME, "android.permission.POST_NOTIFICATIONS")
        with window(3, 900):
            return window_campaign.finish(*window_campaign.start(user, "systemui", out, steps, NAME))


def corners(logs, name, out):
    """The four marks touch the corners of the picture: nothing is cut and nothing is added around it."""
    width, rows, step = window_campaign.pixels(logs, name, out)
    # `sips` writes the rows from the top down, and pixels as blue, green, red.
    at = lambda x, y: tuple(rows[y][x * step:x * step + 3][::-1])
    seen = [at(2, 2), at(width - 3, 2), at(2, -3), at(width - 3, -3)]
    for got, wanted in zip(seen, (RED, GREEN, BLUE, MAGENTA)):
        checked(all(abs(a - b) < 40 for a, b in zip(got, wanted)), f"{name}: corners {seen}")
    return width, len(rows)


def full(out):
    """Native full screen and back: the app redraws for the new shape, and the first picture returns."""
    preview, logs = probe(out, ["wait 1500", "snapshot before", "fullscreen on", "wait 1000", "snapshot full",
                                "fullscreen off", "wait 1000", "snapshot after"])
    shape = re.search(r"fullscreen=true points=(\d+)x(\d+) backing=([\d.]+) drawable=(\d+)x(\d+)", preview)
    checked(shape, preview[-600:])
    points, scale, drawn = (int(shape[1]), int(shape[2])), float(shape[3]), (int(shape[4]), int(shape[5]))
    checked(abs(points[0] / points[1] - drawn[0] / drawn[1]) < 0.03, f"shape {points} drawn {drawn}")
    checked(corners(logs, "full", out) == drawn, "the picture is not the drawable")
    corners(logs, "before", out)
    seen = window_campaign.digests(preview)
    checked(seen["before"] == seen["after"] != seen["full"], "the window did not come back to its first picture")
    print(f"screen {points[0] * scale:.0f}x{points[1] * scale:.0f} drawn {drawn[0]}x{drawn[1]} "
          f"magnified {points[0] * scale / drawn[0]:.2f}")


def shapes(out):
    """Tall, square, wide and narrow windows: whole picture each time, and back to the first one."""
    sizes = [(1080, 1080), (1080, 680), (1080, 480), (600, 2400), (1080, 2400)]
    steps = [s for w, h in sizes for s in (f"resize {w} {h}", "wait 500", f"snapshot s{w}x{h}")]
    preview, logs = probe(out, ["wait 1500", "snapshot first", *steps])
    for w, h in sizes:
        checked(corners(logs, f"s{w}x{h}", out) == (w, h), f"{w}x{h}")
    seen = window_campaign.digests(preview)
    checked(seen["first"] == seen["s1080x2400"], "the window did not come back to its first picture")


def toast(out):
    """A toast stays in the window, over the app, and never becomes a notification of the Mac."""
    preview, logs = probe(out, ["wait 1500", "tap 540 1100", "wait 800", "snapshot shown", "wait 5000", "snapshot gone"],
                          allow=True)
    checked(preview.count("toast shown") == 1 and preview.count("toast hidden") == 1, preview[-600:])
    checked("AETHER_NOTICE" not in preview, "the toast left the window")


def notify(out):
    """Allowed, a notification goes to the launcher with its action; without launcher the app still works."""
    preview, logs = probe(out, ["wait 1500", "tap 540 1600", "wait 1000", "expect 100 640 900 160 POSTED",
                                "tap 540 2060", "wait 800", "expect 100 640 900 160 CANCELLED"], allow=True)
    checked("toast shown" not in preview, "the app answered with a toast")


def leave(out):
    """An app that ends its own process closes in order and opens again. A crash stays a failure."""
    ways = [("kill", 135, 0), ("exit", 405, 0), ("throw", 675, None), ("abort", 945, None), ("kill-again", 135, 0)]
    with container_campaign.home(out) as user:
        subprocess.run([ROOT / "tests/fixtures/system-ui-probe/build.sh", out], check=True, capture_output=True)
        user("install", "--yes", out / "systemui.apk")
        for name, x, wanted in ways:
            place = out / name
            place.mkdir()
            with window(3, 900):
                child, log = window_campaign.start(user, "systemui", place, ["wait 1500", f"tap {x} 400", "wait 9000"], NAME)
                code = child.wait(60)
            log.seek(0)
            text = log.read()
            logs = ROOT / "target/differential" / re.search(r"activity-[0-9a-f]{32}", text)[0]
            guest = (logs / "activity-probe.stderr").read_text(errors="replace")
            ordered = "supervisor: encerrado pelo próprio aplicativo" in text
            print(name, "code", code, "ordered", ordered, logs.name)
            if wanted == 0:
                checked(code == 0 and ordered, f"{name}: exit {code}: {text[-600:]}")
                checked(not window_campaign.FATAL.search(guest), f"{name}: fatal line in {logs.name}")
            else:
                checked(code != 0 and not ordered, f"{name}: a crash passed as an ordinary end")


if __name__ == "__main__":
    cli = Path(sys.argv[1]).resolve()
    container_campaign.CLI = window_campaign.CLI = cli
    root = suite_store.destination(ROOT / "target/differential", "aet142", uuid.uuid4().hex[:10])
    plan = [[Case(label, task, title, action)] for label, task, title, action in (
        ("full", "AET-142", "Tela cheia nativa e retorno", full),
        ("shapes", "AET-142", "Proporções alta, quadrada, larga e estreita", shapes),
        ("toast", "AET-185", "Toast dentro da janela", toast),
        ("notify", "AET-185", "Notificação publicada e retirada", notify),
        ("leave", "AET-172", "App que encerra o próprio processo", leave))
        if not sys.argv[2:] or label in sys.argv[2:]]
    sys.exit(run(plan, root, workers=1))
