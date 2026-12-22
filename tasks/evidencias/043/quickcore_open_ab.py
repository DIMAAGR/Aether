"""AET-043: opening of the Counter in QuickCore with two builds, on one volume and in ABBA order.

quickcore_open_ab.py <before> <after> [pairs]
One opening of each build warms the caches and is not counted. A sample that failed while somebody used the Mac is
printed and repeated after the Mac rests again, at most four times in the whole run. Any other failure ends the run.
Uses a disposable HOME.
"""
from pathlib import Path
import re
import statistics
import subprocess
import sys
import time

root = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(root / p) for p in ("tests/differential", "tests/support", "tasks/evidencias/172")]
import container_campaign as campaign
import suite_store
from compat_sources import checked
from idle import wait_idle, window

builds = {"before": Path(sys.argv[1]).resolve(), "after": Path(sys.argv[2]).resolve()}
pairs = int(sys.argv[3]) if sys.argv[3:] else 6
campaign.CLI = builds["before"]
NAMES = ("CLI → Metal", "serviços até spawn", "processo e ART até attach", "vínculo até finishAttach", "pico físico (MiB)")
out = root / "target/differential/suites/aet-043" / f"{time.strftime('%Y%m%d-%H%M%S')}-quickcore-open-ab"
suite_store.rotate(out)
out.mkdir(parents=True)
rows = {kind: {name: [] for name in NAMES} for kind in builds}


repeated = []


def touched(seconds):
    text = subprocess.run(["ioreg", "-c", "IOHIDSystem", "-r", "-d", "1"], capture_output=True, text=True, check=True).stdout
    return int(re.search(r'"HIDIdleTime" = (\d+)', text)[1]) < seconds * 1e9


def sample(user, kind, turn):
    wait_idle(5, 1800)
    start = time.monotonic()
    done = subprocess.run([builds[kind], "run", campaign.COUNTER_NAME, "--regime", "quickcore", "--bench", "--repeat", "1"],
                          cwd=root, env=user.env, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=100)
    (out / f"{turn}-{kind}.log").write_text(done.stdout + done.stderr)
    if done.returncode and touched(time.monotonic() - start + 1) and len(repeated) < 4:
        repeated.append((turn, kind))
        print(turn, kind, "repeated: the Mac was in use", flush=True)
        return sample(user, kind, turn)
    checked(done.returncode == 0, f"{kind} {turn}: exit {done.returncode} {done.stderr[-400:]}")
    found = {name: float(re.search(re.escape(name) + r".*?mediana ([\d.]+)", done.stdout)[1]) for name in NAMES}
    print(turn, kind, " ".join(f"{v:.0f}" for v in found.values()), flush=True)
    return found


with window(10, 900), campaign.home(out / "volume") as user:
    user("install", "--yes", campaign.COUNTER)
    for kind in builds:
        sample(user, kind, "warm")
    for turn in range(pairs):
        for kind in (("before", "after"), ("after", "before"))[turn % 2]:
            for name, value in sample(user, kind, turn).items():
                rows[kind][name].append(value)
for name in NAMES:
    a, b = rows["before"][name], rows["after"][name]
    gain = [x - y for x, y in zip(a, b)]
    print(f"{name}: before {statistics.median(a):.1f} [{min(a):.1f}, {max(a):.1f}] after {statistics.median(b):.1f}"
          f" [{min(b):.1f}, {max(b):.1f}] paired gain {statistics.median(gain):.1f}, better in {sum(g > 0 for g in gain)}/{pairs}")
print("approved", out)
