"""Time from a touch in the window to the first frame drawn after it.

touch_latency.py <activity evidence folder> [...]
Reads the presenter log, so it also covers an app that draws by itself, such
as a Flutter one. Both ends use the clock of the presenter. The frame is the
first one received after the touch was sent to the app: an animation that was
already running shortens it, so use a script that waits between touches. A
touch with no frame before the next one is counted apart, never as a time.
"""
from pathlib import Path
import re
import sys

for folder in map(Path, sys.argv[1:]):
    text = (folder / "preview.stdout").read_text(errors="replace")
    frames = [tuple(map(int, m)) for m in re.findall(
        r"^frame id=\d+ received_ns=(\d+) submit_ns=\d+ presented_ns=(\d+)", text, re.M)]
    down = [tuple(map(int, m)) for m in re.findall(
        r"^pointer id=\d+ action=0 received_ns=(\d+) mapped_ns=\d+ sent_ns=(\d+)", text, re.M)]
    times, still = [], 0
    later = [received for received, _ in down[1:]] + [float("inf")]
    for (received, sent), following in zip(down, later):
        shown = next((presented for got, presented in frames if got > sent), None)
        if shown is None or shown > following:
            still += 1
        else:
            times.append((shown - received) / 1e6)
    times.sort()
    at = lambda p: times[min(len(times) - 1, len(times) * p // 100)]
    print(folder.name, f"touches={len(down)} without_frame={still}",
          *(f"p{p}={at(p):.1f}" for p in (50, 95, 99)) if times else "", f"max={times[-1]:.1f}" if times else "")
