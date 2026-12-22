"""AET-050: our own Flutter counter, compiled to AOT in release, in QuickCore.

flutter_campaign.py CLI [case...]   Needs the counter-audit build and an unlocked Mac nobody is using.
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

NAME = "org.example.fluttercounter"
WHITE, AMBER = (255, 255, 255), (255, 193, 7)
ADD = "tap 912 2232"


def session(user, out, name, steps):
    place = out / name
    place.mkdir()
    with window(3, 900):
        preview, logs = window_campaign.finish(*window_campaign.start(user, "flutter", place, steps, NAME))
    guest = (logs / "activity-probe.stderr").read_text(errors="replace")
    print(name, logs.name, "first_frame_ms", re.search(r"first_frame_ms=([\d.]+)", preview)[1])
    return window_campaign.digests(preview), logs, [int(n) for n in re.findall(r"counter=(\d+)", guest)]


def background(logs, name, out):
    """The background left of the number, halfway down. It follows the counter."""
    width, rows, step = window_campaign.pixels(logs, name, out)
    x, y = width // 12, len(rows) // 2
    return tuple(rows[y][x * step:x * step + 3][::-1])


def near(got, wanted):
    return all(abs(a - b) < 16 for a, b in zip(got, wanted))


def install(user, out):
    subprocess.run([ROOT / "tests/fixtures/flutter-counter/build.sh", out], check=True, capture_output=True)
    user("install", "--yes", out / "flutter-counter.apk")


def counter(out):
    """Each tap runs Dart and draws one more number. The app opens again from zero."""
    with container_campaign.home(out) as user:
        install(user, out)
        seen, logs, counts = session(user, out, "count", [
            "wait 3000", "snapshot zero", ADD, "wait 1200", "snapshot one", ADD, "wait 1200", "snapshot two"])
        checked(counts == [1, 2], f"Dart counted {counts}")
        checked(len({seen[n] for n in ("zero", "one", "two")}) == 3, f"repeated pictures {seen}")
        for name, wanted in (("zero", WHITE), ("one", AMBER), ("two", WHITE)):
            got = background(logs, name, out)
            checked(near(got, wanted), f"{name}: background {got}")
        again, _, counts = session(user, out, "again", ["wait 3000", "snapshot zero"])
        checked(counts == [] and again["zero"] == seen["zero"], "the second opening differs from the first")


def shape(out):
    """The engine draws again for another window size and keeps the counter."""
    with container_campaign.home(out) as user:
        install(user, out)
        seen, logs, counts = session(user, out, "shape", [
            "wait 3000", ADD, "wait 1200", "snapshot before", "resize 1080 1400", "wait 1500", "snapshot small",
            "resize 1080 2400", "wait 1500", "snapshot after"])
        checked(counts == [1], f"Dart counted {counts}")
        width, rows, _ = window_campaign.pixels(logs, "small", out)
        checked((width, len(rows)) == (1080, 1400), f"drawn {width}x{len(rows)}")
        checked(near(background(logs, "small", out), AMBER), "the counter was lost")
        checked(seen["before"] == seen["after"] != seen["small"], "the window did not come back to its picture")


if __name__ == "__main__":
    cli = Path(sys.argv[1]).resolve()
    container_campaign.CLI = window_campaign.CLI = cli
    root = suite_store.destination(ROOT / "target/differential", "aet050", uuid.uuid4().hex[:10])
    plan = [[Case(label, "AET-050", title, action)] for label, title, action in (
        ("counter", "Contador Flutter: quadro inicial, cliques e reabertura", counter),
        ("shape", "Contador Flutter em outro tamanho de janela", shape))
        if not sys.argv[2:] or label in sys.argv[2:]]
    sys.exit(run(plan, root, workers=1))
