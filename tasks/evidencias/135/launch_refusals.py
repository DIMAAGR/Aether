"""AET-135 S5/S8: the real PackageManager and ActivityManager refuse what changed while the client waited.

launch_refusals.py [aether with counter-audit]   One SystemServer environment in a disposable HOME. Each fault
changes one request of the client. The app must not start, and the untouched client must open it afterwards.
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

cli = Path(sys.argv[1]).resolve() if sys.argv[1:] else campaign.CLI
FATAL = re.compile(r"SIGABRT|Fatal signal|FATAL EXCEPTION|JNI DETECTED ERROR")
# The fault, the changed call and the requests that were answered, the refusal included.
FAULTS = {"certificate": [169, 11, 114, 11, 169], "removed": [169, 11, 114, 11], "user": [169, 11, 114],
          "start": [169, 11, 114, 11, 169, 140]}
DESCRIPTOR = 0x5F4E5446
out = root / "target/differential/suites/aet-135" / f"{time.strftime('%Y%m%d-%H%M%S')}-launch-refusals"
suite_store.rotate(out)
out.parent.mkdir(parents=True, exist_ok=True)


def opened(user, fault=None):
    log = out / f"{fault or 'clean'}.log"
    with open(log, "w") as file:
        code = subprocess.run(
            [cli, "run", campaign.COUNTER, "--env", "lab", "--regime", "systemserver", "-l", "--hold", "1"], cwd=root,
            env=user.env | ({"AETHER_TEST_CLIENT_FAULT": fault} if fault else {}), stdin=subprocess.DEVNULL,
            stdout=file, stderr=subprocess.STDOUT, timeout=240).returncode
    logs = root / "target/differential" / re.findall(r"activity-[0-9a-f]{32}", log.read_text(errors="replace"))[-1]
    read = lambda name: (logs / name).read_text(errors="replace") if (logs / name).exists() else ""
    accepted = "ActivityManager accepted " in read("installer.stdout")
    calls = [int(c) for c in re.findall(r"^shell reply handle=\d+ code=(\d+)$", read("installer.stderr"), re.M)]
    calls = [c for c in calls if c != DESCRIPTOR]
    spawned = '"activity.spawn"' in read("activation.jsonl")
    print(f"{fault or 'clean'} exit={code} accepted={accepted} calls={calls} app_spawned={spawned} "
          f"evidence={logs.name}", flush=True)
    for name in ("managed.stderr", "activity-probe.stderr"):
        checked(not FATAL.search(read(name)), f"fatal line in {name}")
    if fault:
        checked(code != 0 and not accepted and not spawned, f"{fault} was not refused")
        checked(calls == FAULTS[fault], f"{fault}: {calls}")
        checked("launch-client: fault at" in read("installer.stderr"), "the fault did not happen")
    else:
        checked(code == 0 and accepted, "the clean opening failed")


with campaign.home(out) as user, window(3, 900):
    opened(user)
    for fault in FAULTS:
        opened(user, fault)
    opened(user)
print("approved", out)
