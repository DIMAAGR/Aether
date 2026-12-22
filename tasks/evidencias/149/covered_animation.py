"""AET-149: close a covered window while its app is drawing. The app must still pause, stop and be destroyed.

covered_animation.py <aether> <aether before the correction> [covered closings]
Our Counter under SystemServer, one environment in a disposable HOME. The covering window takes no focus. The
script taps right before the close, so the ripple draws beyond the returned frame. The previous binary is the
negative control: it must refuse those frames and, with no buffer
left, time out waiting for the app. Whether the app draws between the
returned frame and the hidden window is a race, so `late_frames` counts it, the corrected closings must reach it at
least once, and the control repeats up to 8 times until it does. Prints one line per session.
The environment is prepared by an ordinary opening first. A failed preparation is printed and repeated in a new
environment, at most twice. After it only a session that lost the focus to someone using the Mac is printed and
repeated, at most twice.
"""
from pathlib import Path
import re
import subprocess
import sys
import time

root = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(root / p) for p in ("tests/differential", "tests/support", "tasks/evidencias/172")]
import container_campaign as campaign
import suite_store
from compat_sources import checked
from idle import window

new, old = (Path(p).resolve() for p in sys.argv[1:3])
times = int(sys.argv[3]) if sys.argv[3:] else 5
FATAL = re.compile(r"SIGABRT|Fatal signal|FATAL EXCEPTION|JNI DETECTED ERROR")
SCRIPT = "wait 2500\ntap 540 1290\nwait 60\nclose\n"
LIFE = ["observing", "paused", "stopped", "destroyed finishing"]
environment = "lab"
out = root / "target/differential/suites/aet-149" / f"{time.strftime('%Y%m%d-%H%M%S')}-covered-animation"
suite_store.rotate(out)
out.parent.mkdir(parents=True, exist_ok=True)


def session(user, lid_bin, name, cli, cover=True, stuck=False):
    for turn in range(3):
        with window(3, 900):
            late = attempt(user, lid_bin, name + "b" * turn, cli, cover, stuck)
        if late is not None:
            return late
    raise SystemExit(f"{name}: the Mac stayed in use")


def attempt(user, lid_bin, name, cli, cover, stuck):
    path = user.path / "covered.script"
    path.write_text(SCRIPT)
    log = out / f"{name}.log"
    lid = subprocess.Popen([lid_bin, "1.2"], stdout=subprocess.PIPE, text=True) if cover else None
    try:
        if lid:
            checked(lid.stdout.readline() == "lid ready\n", "no covering window")
        with open(log, "w") as file:
            code = subprocess.run(
                [cli, "run", campaign.COUNTER, "--env", environment, "--regime", "systemserver", "-l", "--hold", "60"],
                cwd=root, env=user.env | {"AETHER_APP_SCRIPT": str(path)}, stdin=subprocess.DEVNULL, stdout=file,
                stderr=subprocess.STDOUT, timeout=240).returncode
    finally:
        if lid:
            lid.terminate()
    covered = lid is not None and "covered window=" in lid.stdout.read()
    logs = root / "target/differential" / re.findall(r"activity-[0-9a-f]{32}", log.read_text(errors="replace"))[-1]
    read = lambda n: (logs / n).read_text(errors="replace")
    if "script failure=focus" in read("preview.stdout"):
        print(f"{name} exit={code} someone used the Mac, repeated evidence={logs.name}", flush=True)
        return None
    compositor = read("authority.stderr")
    returned, refused = compositor.count("covered layer="), compositor.count("cached drawing rejected")
    interval = re.split(r"hidden_by_policy=true", compositor.partition("covered layer=")[2])[0]
    late = interval.count(": drawing layer=") + interval.count("cached drawing rejected")
    life = re.findall(r"^visual: (\w+(?: finishing)?) ", read("activity-probe.stdout"), re.M)
    print(f"{name} exit={code} covered={covered} returned={returned} late_frames={late} refused={refused} "
          f"life={'/'.join(life)} evidence={logs.name}", flush=True)
    checked(covered == cover, f"{name}: the desktop did not allow the cover")
    checked(not any(FATAL.search(p.read_text(errors="replace")) for p in logs.glob("*.stderr")), f"{name}: fatal line")
    checked(returned == int(cover), f"{name}: returned {returned}")
    if stuck and code == 0:
        # One or two refused frames still leave the app a buffer to go on with.
        checked(life == LIFE, f"{name}: {life}")
        return 0
    if stuck:
        checked(refused and LIFE[-1] not in life, f"{name}: failed for another reason")
    else:
        checked(code == 0 and not refused and life == LIFE, f"{name}: {log.read_text(errors='replace')[-400:]}")
    return late


with campaign.home(out) as user:
    lid_bin = user.path / "lid"
    subprocess.run(["xcrun", "swiftc", "-parse-as-library", root / "tasks/evidencias/172/lid.swift", "-o", lid_bin],
                   check=True)
    for turn in range(3):
        environment = f"lab{turn}"
        with window(3, 900), open(out / f"prepare-{turn}.log", "w") as file:
            code = subprocess.run(
                [new, "run", campaign.COUNTER, "--env", environment, "--regime", "systemserver", "-l", "--hold", "1"],
                cwd=root, env=user.env, stdin=subprocess.DEVNULL, stdout=file, stderr=subprocess.STDOUT,
                timeout=240).returncode
        reason = re.findall(r"^aether run: .{0,200}", (out / f"prepare-{turn}.log").read_text(errors="replace"), re.M)
        print(f"prepare-{turn} exit={code} {reason[-1] if code and reason else ''}", flush=True)
        if code == 0:
            break
    checked(code == 0, "no environment was prepared")
    session(user, lid_bin, "uncovered", new, cover=False)
    reached = [session(user, lid_bin, f"covered-{turn + 1}", new) for turn in range(times)]
    checked(any(reached), "no corrected closing drew in the interval")
    checked(any(session(user, lid_bin, f"before-{turn + 1}", old, stuck=True) for turn in range(8)),
            "the control never blocked")
print("approved", out)
