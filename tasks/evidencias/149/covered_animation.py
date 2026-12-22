"""AET-149: close a covered window while its app is drawing. The app must still pause, stop and be destroyed.

covered_animation.py <aether> <aether before the correction> [covered closings]
Our Counter under SystemServer, one environment in a disposable HOME. The covering window takes no focus. The
script taps right before the close, so the ripple draws beyond the returned frame. The previous binary is the
negative control: it must refuse those frames and time out waiting for the app. Prints one line per session.
"""
from pathlib import Path
import re
import subprocess
import sys
import time

root = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(root / p) for p in ("tests/differential", "tests/support", "tasks/evidencias/172")]
import container_campaign as campaign
from compat_sources import checked
from idle import window

new, old = (Path(p).resolve() for p in sys.argv[1:3])
times = int(sys.argv[3]) if sys.argv[3:] else 5
FATAL = re.compile(r"SIGABRT|Fatal signal|FATAL EXCEPTION|JNI DETECTED ERROR")
SCRIPT = "wait 2500\ntap 540 1290\nwait 60\nclose\n"
LIFE = ["observing", "paused", "stopped", "destroyed finishing"]
out = root / "target/differential" / f"covered-animation-{time.strftime('%Y%m%d-%H%M%S')}"


def session(user, lid_bin, name, cli, cover=True, stuck=False):
    path = user.path / "covered.script"
    path.write_text(SCRIPT)
    log = out / f"{name}.log"
    lid = subprocess.Popen([lid_bin, "1.2"], stdout=subprocess.PIPE, text=True) if cover else None
    try:
        if lid:
            checked(lid.stdout.readline() == "lid ready\n", "no covering window")
        with open(log, "w") as file:
            code = subprocess.run(
                [cli, "run", campaign.COUNTER, "--env", "lab", "--regime", "systemserver", "-l", "--hold", "60"],
                cwd=root, env=user.env | {"AETHER_APP_SCRIPT": str(path)}, stdin=subprocess.DEVNULL, stdout=file,
                stderr=subprocess.STDOUT, timeout=240).returncode
    finally:
        if lid:
            lid.terminate()
    covered = lid is not None and "covered window=" in lid.stdout.read()
    logs = root / "target/differential" / re.findall(r"activity-[0-9a-f]{32}", log.read_text(errors="replace"))[-1]
    read = lambda n: (logs / n).read_text(errors="replace")
    compositor = read("authority.stderr")
    returned, refused = compositor.count("covered layer="), compositor.count("cached drawing rejected")
    hidden = compositor.partition("covered layer=")[2].count("released hidden")
    life = re.findall(r"^visual: (\w+(?: finishing)?) ", read("activity-probe.stdout"), re.M)
    print(f"{name} exit={code} covered={covered} returned={returned} late_frames={hidden} refused={refused} "
          f"life={'/'.join(life)} evidence={logs.name}", flush=True)
    checked(covered == cover, f"{name}: the desktop did not allow the cover")
    checked(not any(FATAL.search(p.read_text(errors="replace")) for p in logs.glob("*.stderr")), f"{name}: fatal line")
    checked(returned == int(cover), f"{name}: returned {returned}")
    if stuck:
        checked(code != 0 and refused and LIFE[-1] not in life, f"{name}: the control did not fail as declared")
    else:
        checked(code == 0 and not refused and life == LIFE, f"{name}: {log.read_text(errors='replace')[-400:]}")


with campaign.home(out) as user, window(3, 900):
    lid_bin = user.path / "lid"
    subprocess.run(["xcrun", "swiftc", "-parse-as-library", root / "tasks/evidencias/172/lid.swift", "-o", lid_bin],
                   check=True)
    session(user, lid_bin, "uncovered", new, cover=False)
    for turn in range(times):
        session(user, lid_bin, f"covered-{turn + 1}", new)
    session(user, lid_bin, "before", old, stuck=True)
print("approved", out)
