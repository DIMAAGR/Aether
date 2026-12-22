"""AET-149: every service of a SystemServer session leaves in order, scripted close and refused scripts alike.

ordered_exit.py [aether] [openings]   One environment in a disposable HOME. The app is our Counter: a third-party
APK does not open in this regime. Prints one line per session. The `late` session freezes the app for 1.5 s right
after the close request, past the 500 ms that ActivityManager waits for its pause.
"""
import json
import os
from pathlib import Path
import re
import signal
import subprocess
import sys
import threading
import time

root = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(root / p) for p in ("tests/differential", "tests/support", "tasks/evidencias/172")]
import container_campaign as campaign
import suite_store
from compat_sources import checked
from idle import window

cli = Path(sys.argv[1]).resolve() if sys.argv[1:] else campaign.CLI
times = int(sys.argv[2]) if sys.argv[2:] else 10
FATAL = re.compile(r"SIGABRT|Fatal signal|FATAL EXCEPTION|JNI DETECTED ERROR|getAndExecuteCommand")
GOOD = "wait 1000\nsnapshot first\ntap 540 1290\nwait 700\nsnapshot second\nclose\n"
CONTROLS = {
    "malformed": ("tap 540\nclose\n", "script failure=malformed"),
    "mismatch": (f"wait 1000\nmatch 0 0 1080 600 {'0' * 64}\nclose\n", "script failure=timeout step=2"),
    "unmatched": ("wait 1000\nexpect 0 0 1080 600 zzzz\nclose\n", "script failure=timeout step=2"),
}
out = root / "target/differential/suites/aet-149" / f"{time.strftime('%Y%m%d-%H%M%S')}-ordered-exit"
suite_store.rotate(out)
out.parent.mkdir(parents=True, exist_ok=True)


def freeze(log, done):
    """Stop our own app process, named by the session record, once the window asked to close."""
    while not done.is_set():
        time.sleep(0.01)
        found = re.findall(r"activity-[0-9a-f]{32}", log.read_text(errors="replace")) if log.exists() else []
        logs = root / "target/differential" / found[-1] if found else None
        if logs is None or not (logs / "preview.stdout").exists() or "close sent" not in (logs / "preview.stdout").read_text():
            continue
        rows = map(json.loads, (logs / "activation.jsonl").read_text().splitlines())
        [pid] = [row["pid"] for row in rows if row["event"] == "activity.spawn"]
        os.kill(pid, signal.SIGSTOP)
        time.sleep(1.5)
        os.kill(pid, signal.SIGCONT)
        print(f"froze pid={pid}", flush=True)
        return


def session(user, name, script, reason=None, late=False):
    path = user.path / f"{name}.script"
    path.write_text(script)
    log = out / f"{name}.log"
    done = threading.Event()
    if late:
        threading.Thread(target=freeze, args=(log, done)).start()
    with open(log, "w") as file:
        code = subprocess.run(
            [cli, "run", campaign.COUNTER, "--env", "lab", "--regime", "systemserver", "-l", "--hold", "60"], cwd=root,
            env=user.env | ({"AETHER_APP_SCRIPT": str(path)} if script else {}), stdin=subprocess.DEVNULL,
            stdout=file, stderr=subprocess.STDOUT, timeout=240).returncode
    done.set()
    logs = root / "target/differential" / re.findall(r"activity-[0-9a-f]{32}", log.read_text(errors="replace"))[-1]
    preview = (logs / "preview.stdout").read_text(errors="replace")
    if reason:
        checked(code != 0 and reason in preview.splitlines(), f"{name}: {code} {preview[-300:]}")
    else:
        checked(code == 0 and "script complete" in preview, f"{name}: {code} {preview[-300:]}")
        first, second = re.findall(r"snapshot=\w+ frame=\d+ sha256=(\w+)", preview)
        checked(first != second, f"{name}: the tap changed nothing")
    for file in logs.glob("*.stderr"):
        checked(not FATAL.search(file.read_text(errors="replace")), f"{name}: fatal line in {file}")
    events = (logs / "activation.jsonl").read_text()
    ordered = "worker.provider.before_stop" in events
    print(f"{name} exit={code} provider_stopped_in_order={ordered} evidence={logs.name}", flush=True)


with campaign.home(out) as user, window(3, 900):
    session(user, "late", GOOD, late=True)
    for turn in range(times):
        session(user, f"open-{turn + 1}", GOOD)
    for name, (script, reason) in CONTROLS.items():
        session(user, name, script, reason)
print("approved", out)
