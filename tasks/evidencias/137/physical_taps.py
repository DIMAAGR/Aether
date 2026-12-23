"""AET-137 S7: a person taps the Latency Probe, on Aether or on the reference Android. Nothing records the screen.

physical_taps.py aether <aether> <latency probe apk> [seconds]
physical_taps.py android <adb serial> <latency probe apk> [seconds]
The probe itself times each tap inside the app: from the event to the app, to the click, to the new drawing.
On Aether the times start in the presenter, and on the emulator in its virtual touch panel, so the time on
screen is outside both. Without a time, the session lasts until the person closes the window, or on Android
until four seconds pass without a new tap after the twentieth. The first tap is reported apart. A session without 20 taps is not approved.
"""
import re
import statistics
import subprocess
import sys
import time
from pathlib import Path

root = Path(__file__).resolve().parents[3]
system, where, apk = sys.argv[1], sys.argv[2], Path(sys.argv[3]).resolve()
seconds = int(sys.argv[4]) if sys.argv[4:] else 0
TAP = re.compile(r"tap (\d+) event-dispatch=([\d.]+) dispatch-callback=([\d.]+) callback-draw=([\d.]+)")
FATAL = re.compile(r"SIGABRT|Fatal signal|FATAL EXCEPTION|JNI DETECTED ERROR")


def aether():
    run = subprocess.run([where, "run", apk, "--ephemeral", "--regime", "quickcore", "-l"]
                         + (["--hold", str(seconds)] if seconds else []),
                         cwd=root, stdin=subprocess.DEVNULL, capture_output=True, text=True, errors="replace",
                         timeout=(seconds or 1800) + 120)
    text = run.stdout + run.stderr
    folder = re.findall(r"activity-[0-9a-f]{32}", text)
    if folder:
        logs = root / "target/differential" / folder[-1]
        text += "".join(p.read_text(errors="replace") for p in sorted(logs.glob("*.stderr")))
        print("evidence", folder[-1])
    print("exit", run.returncode)
    return text


def android():
    def adb(*args):
        return subprocess.run(["adb", "-s", where, *args], capture_output=True, text=True, errors="replace",
                              check=True, timeout=120).stdout
    adb("install", "-r", str(apk))
    adb("logcat", "-c")
    adb("shell", "am", "start", "-W", "-n", "org.example.latency/.LatencyActivity")
    end, last = time.monotonic() + (seconds or 1800), 0
    while time.monotonic() < end:
        time.sleep(4)
        seen = len(TAP.findall(adb("logcat", "-d", "-v", "tag", "-s", "Latency")))
        if not seconds and seen >= 20 and seen == last:
            break
        last = seen
    text = adb("logcat", "-d", "-v", "tag")
    adb("shell", "am", "force-stop", "org.example.latency")
    return text


text = {"aether": aether, "android": android}[system]()
taps = {int(n): [float(v) / 1e3 for v in rest] for n, *rest in TAP.findall(text)}
ready = "ready" in text
print("ready" if ready else "not ready", f"taps={len(taps)} in order={sorted(taps) == list(range(1, len(taps) + 1))}")
for name, rows in (("first", [taps[n] for n in sorted(taps)[:1]]), ("others", [taps[n] for n in sorted(taps)[1:]])):
    for i, part in enumerate(("event-app", "app-click", "click-draw")):
        values = sorted(row[i] for row in rows)
        if values:
            print(f"{name:7} {part:11} n={len(values)} median={statistics.median(values):.1f} "
                  f"p95={values[max(0, -(-len(values) * 95 // 100) - 1)]:.1f} max={values[-1]:.1f} ms")
fatal = "org.example.latency" in text and FATAL.search(text) if system == "android" else FATAL.search(text)
ok = ready and not fatal and len(taps) >= 20 and sorted(taps) == list(range(1, len(taps) + 1))
print("approved" if ok else "not approved")
sys.exit(not ok)
