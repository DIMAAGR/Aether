"""AET-043, AET-137: where the Counter's process spends CPU in QuickCore, while it starts and at the first click.

quickcore_profile.py <aether with counter-audit> [start|click]
Samples the worker at 1 ms and names guest functions with guest_profile.py. The sampler stops the process at each
sample, so the shares are evidence and the times are not. Uses a disposable HOME. Read only.
"""
import os
from pathlib import Path
import signal
import subprocess
import sys
import time

root = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(root / p) for p in ("tests/differential", "tests/support", "tasks/evidencias/172", "tasks/evidencias/134")]
import container_campaign as campaign
import suite_store
import guest_profile as profile
from compat_sources import checked
from idle import window

campaign.CLI = Path(sys.argv[1]).resolve()
kinds = sys.argv[2:] or ["start", "click"]
out = root / "target/differential/suites/aet-043" / f"{time.strftime('%Y%m%d-%H%M%S')}-quickcore-profile"
suite_store.rotate(out)
out.mkdir(parents=True)


def worker(parent):
    """The app's process: the descendant of this session whose command ends in activity-thread."""
    end = time.monotonic() + 20
    while time.monotonic() < end:
        rows = [r.split(None, 2) for r in subprocess.run(["ps", "-axo", "pid=,ppid=,command="], capture_output=True,
                                                         text=True).stdout.splitlines()]
        family = {str(parent)}
        for _ in range(6):
            family |= {r[0] for r in rows if r[1] in family}
        for pid, _, command in rows:
            if pid in family and "activity-thread" in command:
                return pid
        time.sleep(0.01)
    raise SystemExit("worker not found")


def capture(user, kind):
    target = out / kind
    target.mkdir()
    logs_before = set((root / "target/differential").glob("activity-*"))
    env = user.env | ({"AETHER_COUNTER_CLICKS": "1", "AETHER_COUNTER_TARGET": "4", "AETHER_COUNTER_GAP_MS": "2000,2000"}
                      if kind == "click" else {})
    with open(target / "session.log", "w") as log:
        child = subprocess.Popen([campaign.CLI, "run", campaign.COUNTER_NAME, "--regime", "quickcore", "-l", "--hold", "25" if kind == "click" else "12"],
                                 cwd=root, env=env, stdin=subprocess.DEVNULL, stdout=log, stderr=log)
        pid = worker(child.pid)
        if kind == "start":
            # The sampler needs about a second to attach: hold the new process still until it is there.
            os.kill(int(pid), signal.SIGSTOP)
        if kind == "click":
            trace = next(iter(set((root / "target/differential").glob("activity-*")) - logs_before)) / "preview.stdout"
            while not (trace.is_file() and "counter value=0" in trace.read_text()):
                checked(child.poll() is None, "session ended early")
                time.sleep(0.01)
            time.sleep(0.6)
        sampler = subprocess.Popen(["sample", pid, "1" if kind == "click" else "5", "1", "-mayDie", "-file",
                                    str(target / "sample.txt")], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        if kind == "start":
            time.sleep(1.5)
            os.kill(int(pid), signal.SIGCONT)
        checked(sampler.wait(60) == 0, "sample failed")
        maps = subprocess.run(["vmmap", "-wide", pid], capture_output=True, text=True).stdout
        (target / "vmmap.txt").write_text(maps)
        tables = target / "symbols"
        tables.mkdir()
        with (target / "libs.tsv").open("w") as index:
            for i, (base, end, path) in enumerate(profile.libraries(target)):
                addrs, names = profile.symbols(path)
                (tables / f"{i}.tsv").write_text("".join(f"{a:x}\t{n}\n" for a, n in zip(addrs, names)))
                index.write(f"{base:x}\t{end:x}\t{i}\t{path}\n")
        child.wait(60)
    print(f"== {kind} exit={child.returncode}", flush=True)
    profile.report(target, None, 32)


with window(10, 900):
    with campaign.home(out / "volume") as user:
        user("install", "--yes", campaign.COUNTER)
        for kind in kinds:
            capture(user, kind)
print(out)
