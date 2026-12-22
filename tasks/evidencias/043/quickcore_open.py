"""AET-043: the Counter in QuickCore. First opening of a new volume, reopening and CPU at rest.

quickcore_open.py [aether] [new volumes] [reopenings]
The first opening and the reopening keep the framework caches of this checkout and of macOS: neither is a cold disk.
The bench closes a sample that anybody touched. Uses a disposable HOME.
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

if sys.argv[1:]:
    campaign.CLI = Path(sys.argv[1]).resolve()
volumes = int(sys.argv[2]) if sys.argv[2:] else 3
again = int(sys.argv[3]) if sys.argv[3:] else 5
out = root / "target/differential/suites/aet-043" / f"{time.strftime('%Y%m%d-%H%M%S')}-quickcore-open"
suite_store.rotate(out)
out.parent.mkdir(parents=True, exist_ok=True)
out.mkdir()


def bench(user, name, repeat):
    log = out / f"{name}.log"
    with open(log, "w") as file:
        done = subprocess.run([campaign.CLI, "run", campaign.COUNTER_NAME, "--regime", "quickcore", "--bench", "--repeat",
                               str(repeat)], cwd=root, env=user.env, stdin=subprocess.DEVNULL, stdout=file,
                              stderr=subprocess.STDOUT, timeout=60 + 40 * repeat)
    text = log.read_text(errors="replace")
    checked(done.returncode == 0, f"{name}: exit {done.returncode} {text[-600:]}")
    print(f"== {name}")
    print("\n".join(line for line in text.splitlines() if " · " in line and not line.startswith("host global")), flush=True)


def seconds(text):
    total = 0.0
    for part in re.split("[-:]", text):
        total = total * 60 + float(part)
    return total


def rest(user):
    """CPU time of the whole session over 20 s with nobody touching it."""
    child = subprocess.Popen([campaign.CLI, "run", campaign.COUNTER_NAME, "--regime", "quickcore", "--hold", "30"], cwd=root,
                             env=user.env, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

    def used():
        rows = [r.split(None, 3) for r in subprocess.run(["ps", "-axo", "pid=,ppid=,time=,command="], capture_output=True,
                                                         text=True).stdout.splitlines()]
        family = {str(child.pid)}
        for _ in range(6):
            family |= {r[0] for r in rows if r[1] in family}
        return {r[0]: (seconds(r[2]), r[3].split("/")[-1][:60]) for r in rows if r[0] in family}

    time.sleep(8)
    start, before = time.monotonic(), used()
    time.sleep(20)
    after, spent = used(), time.monotonic() - start
    checked(child.wait(60) == 0 and before.keys() == after.keys() and len(after) > 3, "the session changed at rest")
    print(f"== rest {spent:.1f} s, {len(after)} processes")
    for pid, (value, name) in after.items():
        print(f"{(value - before[pid][0]) / spent * 100:6.2f}% {name}")
    print(f"{sum(v[0] - before[p][0] for p, v in after.items()) / spent * 100:6.2f}% total of one core", flush=True)


with window(30, 1200):
    for turn in range(volumes):
        with campaign.home(out / f"volume-{turn}") as user:
            user("install", "--yes", campaign.COUNTER)
            bench(user, f"first-{turn}", 1)
            if turn == volumes - 1:
                bench(user, "again", again)
                rest(user)
print("approved", out)
