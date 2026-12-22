"""Close a session whose dialog or Activity changed while another window covered it.

covered_transitions.py <audit aether> <Fossify Calculator 1.4.0 apk> [repetitions] [case...]
The covering window takes no focus, so the script of the presenter keeps tapping below it. Each case
also runs uncovered. Uses a disposable HOME and one session at a time.
"""
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time

from idle import window

cli, apk = (Path(p).resolve() for p in sys.argv[1:3])
times = int(sys.argv[3]) if sys.argv[3:] else 2
root = Path(__file__).resolve().parents[3]
FATAL = re.compile(r"SIGABRT|Fatal signal|FATAL EXCEPTION|JNI DETECTED ERROR|Exception in thread|^Caused by:", re.M)
MENU, SETTINGS, BACK = "tap 1022 80", "tap 660 210", "tap 74 80"
# When the cover arrives, in seconds after the window, and the script.
CASES = {
    "menu opens covered": (3.0, ["wait 4000", MENU, "wait 1500", "close"]),
    "menu closes covered": (4.2, ["wait 2500", MENU, "wait 2700", "tap 120 600", "wait 1500", "close"]),
    "open menu, then covered": (4.2, ["wait 2500", MENU, "wait 3500", "close"]),
    "Activity starts covered": (4.2, ["wait 2500", MENU, "wait 2700", SETTINGS, "wait 1500", "close"]),
    "Activity ends covered": (6.2, ["wait 2500", MENU, "wait 1500", SETTINGS, "wait 3200", BACK, "wait 1500", "close"]),
    "closed right after the switch": (4.2, ["wait 2500", MENU, "wait 2700", SETTINGS, "wait 30", "close"]),
}
failed = False
with tempfile.TemporaryDirectory(prefix="aether-covered-") as tmp:
    tmp = Path(tmp).resolve()
    env = {k: v for k, v in os.environ.items() if not k.startswith("AETHER_")} | {"HOME": str(tmp)}
    env.setdefault("ANDROID_HOME", str(Path.home() / "Library/Android/sdk"))
    lid_bin = tmp / "lid"
    subprocess.run(["xcrun", "swiftc", "-parse-as-library", Path(__file__).with_name("lid.swift"), "-o", lid_bin], check=True)
    subprocess.run([cli, "install", "--yes", apk], env=env, check=True, capture_output=True)
    app, = (tmp / "Library/Application Support/Aether/Applications").glob("*.aet")

    def session(name, cover):
        delay, steps = CASES[name]
        script = tmp / "steps.script"
        script.write_text("\n".join(steps) + "\n")
        with window(3, 900):
            lid = subprocess.Popen([lid_bin, str(delay)], stdout=subprocess.PIPE, text=True) if cover else None
            try:
                if lid:
                    assert lid.stdout.readline() == "lid ready\n"
                start = time.monotonic()
                run = subprocess.run([cli, "run", app, "--regime", "quickcore", "--hold", "25", "-l"], cwd=root,
                                     env=env | {"AETHER_APP_SCRIPT": str(script)}, capture_output=True, text=True,
                                     errors="replace", timeout=90)
                seconds = time.monotonic() - start
            finally:
                if lid:
                    lid.terminate()
        covered = lid is not None and "covered window=" in lid.stdout.read()
        found = re.search(r"activity-[0-9a-f]{32}", run.stdout + run.stderr)
        logs = root / "target/differential" / found[0]
        read = lambda n: (logs / n).read_text(errors="replace") if (logs / n).exists() else ""
        preview, guest = read("preview.stdout"), read("activity-probe.stderr")
        # The compositor reports on the CLI, not in the evidence folder.
        (logs / "cli.stderr").write_text(run.stderr)
        fatal, complete = FATAL.findall(guest + run.stderr), "script complete " in preview
        good = run.returncode == 0 and not fatal and complete and covered == cover
        print(f"{'ok  ' if good else 'FAIL'} {name} · cover={cover}/{covered} exit={run.returncode} complete={complete} "
              f"seconds={seconds:.1f} withdrawn={preview.count(' withdrawn')} fatal={len(fatal)} {logs.name}", flush=True)
        if not good:
            print("  " + " | ".join(run.stderr.splitlines()[-2:] + preview.splitlines()[-3:])[:700], flush=True)
        return good

    for name in sys.argv[4:] or CASES:
        for cover in [False] + [True] * times:
            failed |= not session(name, cover)
sys.exit(failed)
