"""AET-043: the shared font map draws the same pixels as the map each app used to build.

font_map_pixels.py <aether before> <aether after>   Both with counter-audit.
Draws our Text fixture (13 scripts, 7 families, styles) in QuickCore and compares the window pixel by pixel.
Another app is the negative control. Uses disposable HOMEs.
"""
from pathlib import Path
import shutil
import subprocess
import sys
import time

root = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(root / p) for p in ("tests/differential", "tests/support", "tasks/evidencias/172")]
import container_campaign as campaign
import suite_store
import window_campaign as windows
from compat_sources import checked
from idle import window

builds = {"before": Path(sys.argv[1]).resolve(), "after": Path(sys.argv[2]).resolve()}
out = root / "target/differential/suites/aet-043" / f"{time.strftime('%Y%m%d-%H%M%S')}-font-map-pixels"
suite_store.rotate(out)
out.mkdir(parents=True)
APPS = {"scripts": ("org.example.text", out / "apk/text.apk"),
        "input": ("dev.aether.probes.input", windows.APKS / "input.apk")}
subprocess.run(["sh", root / "tests/fixtures/text-probe/build.sh", out / "apk"], check=True, stdout=subprocess.DEVNULL)
seen = {}
for kind, build in builds.items():
    windows.CLI = campaign.CLI = build
    with campaign.home(out / kind) as user:
        for name, (package, apk) in APPS.items():
            user("install", "--yes", apk)
            with window(3, 900):
                _, logs = windows.finish(*windows.start(user, name, out / kind, ["wait 2500", f"snapshot {name}"], package))
            seen[kind, name] = windows.pixels(logs, name, out)
            shutil.copy(next(logs.glob(f"*-{name}.png")), out / f"{kind}-{name}.png")
            print(kind, name, "drawn", flush=True)
checked(not windows.same_text(seen["before", "scripts"], seen["before", "input"]), "the comparison does not see the text")
for name in APPS:
    checked(windows.same_text(seen["before", name], seen["after", name]), f"{name}: other pixels")
print("same pixels in every script, and another text differs")
print("approved", out)
