"""AET-149: open the app again after PackageManager died between startWrite and finishWrite.

recovered_opening.py [aether]   Prepares one SystemServer environment in a disposable HOME, leaves only the
backup of package-restrictions.xml, and opens it twice: once recovering, once with the pair whole again.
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
FATAL = re.compile(r"SIGABRT|Fatal signal|FATAL EXCEPTION|JNI DETECTED ERROR")
RECOVERED = "package-cache: authenticated restrictions backup, original cold recovery"
out = root / "target/differential/suites/aet-149" / f"{time.strftime('%Y%m%d-%H%M%S')}-recovered-opening"
suite_store.rotate(out)
out.parent.mkdir(parents=True, exist_ok=True)


def opened(user, recovering):
    before = len(user.log)
    campaign.sampled(user, "run", campaign.COUNTER, "--env", "lab", "--regime", "systemserver", "-l", "--hold", "1")
    text = user.log[before:]
    logs = root / "target/differential" / re.findall(r"activity-[0-9a-f]{32}", text)[-1]
    shell = (logs / "installer.stdout").read_text(errors="replace")
    checked("ActivityManager accepted " in shell, shell[-300:])
    checked((RECOVERED in text) == recovering, f"recovery expected {recovering}")
    for name in ("managed.stderr", "activity-probe.stderr"):
        checked(not FATAL.search((logs / name).read_text(errors="replace")), f"fatal line in {name}")
    print(f"recovering={recovering} evidence={logs.name}", flush=True)


with campaign.home(out) as user, window(3, 900):
    opened(user, False)
    volumes = [p.parent for p in user.path.rglob("anchor") if (p.parent / "objects").is_dir()]
    checked(len(volumes) == 1, volumes)
    staged = subprocess.run(
        ["cargo", "test", "--lib", "--features", "counter-audit",
         "stage_disposable_restrictions_recovery", "--", "--ignored", "--nocapture"], cwd=root, text=True,
        capture_output=True, env=user.env | {"HOME": str(Path.home()), "CARGO_INCREMENTAL": "0",
                                             "AETHER_TEST_DISPOSABLE_VOLUME": str(volumes[0])})
    checked(staged.returncode == 0 and "backup only" in staged.stdout, staged.stdout[-600:] + staged.stderr[-600:])
    opened(user, True)
    opened(user, False)
print("approved", out)
