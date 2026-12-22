"""AET-135 S9: the client that opens the Counter opens our other apps too, prepared and opened by SystemServer.

fixtures.py [aether]   One disposable environment per app, in a disposable HOME.
"""
from pathlib import Path
import re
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
out = root / "target/differential/suites/aet-135" / f"{time.strftime('%Y%m%d-%H%M%S')}-client-fixtures"
suite_store.rotate(out)
out.parent.mkdir(parents=True, exist_ok=True)
with campaign.home(out) as user, window(3, 900):
    for app in ("hello", "input", "layout"):
        before = len(user.log)
        campaign.sampled(user, "run", campaign.COUNTER.with_name(f"{app}.apk"), "--ephemeral", "--regime",
                         "systemserver", "-l", "--hold", "1")
        logs = root / "target/differential" / re.findall(r"activity-[0-9a-f]{32}", user.log[before:])[-1]
        calls = re.findall(r"^shell reply handle=\d+ code=(\d+)$", (logs / "installer.stderr").read_text(), re.M)
        checked("ActivityManager accepted " in (logs / "installer.stdout").read_text() and calls[-1] == "140", app)
        for name in ("managed.stderr", "activity-probe.stderr"):
            checked(not FATAL.search((logs / name).read_text(errors="replace")), f"{app}: fatal line in {name}")
        print(f"{app} opened evidence={logs.name}", flush=True)
print("approved", out)
