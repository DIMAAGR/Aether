"""Close a real QuickCore session whose window another window covers.

covered_session.py <aether> <apk> [--expect-failure]
Runs one uncovered control and one covered session in a disposable HOME.
Needs an unlocked graphical session. Never touches the user's installation.
"""
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time

cli, apk = (Path(p).resolve() for p in sys.argv[1:3])
broken = sys.argv[3:] == ["--expect-failure"]
root = Path(__file__).resolve().parents[3]
FATAL = re.compile(r"SIGABRT|Fatal signal|FATAL EXCEPTION|JNI DETECTED ERROR")
HOLD = 5

with tempfile.TemporaryDirectory(prefix="aether-covered-") as tmp:
    # The confined worker needs the real path, not the /var link.
    tmp = str(Path(tmp).resolve())
    env = dict(os.environ, HOME=tmp)
    env.setdefault("ANDROID_HOME", str(Path.home() / "Library/Android/sdk"))
    lid_bin = Path(tmp) / "lid"
    subprocess.run(["xcrun", "swiftc", "-parse-as-library", Path(__file__).with_name("lid.swift"), "-o", lid_bin], check=True)
    subprocess.run([cli, "install", "--yes", apk], env=env, check=True)
    folder, = (Path(tmp) / "Library/Application Support/Aether/Applications").glob("*.aet")

    def session(cover):
        before = set((root / "target/differential").glob("activity-*"))
        lid = subprocess.Popen([lid_bin, "1.5"], stdout=subprocess.PIPE, text=True) if cover else None
        try:
            if lid:
                assert lid.stdout.readline() == "lid ready\n"
            start = time.monotonic()
            run = subprocess.run([cli, "run", folder, "--regime", "quickcore", "--hold", str(HOLD), "-l"],
                                 env=env, capture_output=True, text=True, errors="replace", timeout=60)
            elapsed = time.monotonic() - start
        finally:
            if lid:
                lid.terminate()
        covered = lid is not None and "covered window=" in lid.stdout.read()
        new = [p for p in set((root / "target/differential").glob("activity-*")) - before
               if (p / "preview.stdout").exists()]
        assert len(new) == 1, (run.returncode, run.stderr[-1500:])
        preview = (new[0] / "preview.stdout").read_text(errors="replace")
        guest = (new[0] / "activity-probe.stderr").read_text(errors="replace")
        withdrawn = preview.count(" withdrawn\n")
        print(f"cover={cover} covered={covered} exit={run.returncode} seconds={elapsed:.1f} "
              f"frames={len(re.findall('^presented=', preview, re.M))} withdrawn={withdrawn} "
              f"fatal={len(FATAL.findall(guest))} evidence={new[0].name}", flush=True)
        print("  " + " | ".join(preview.splitlines()[-4:]))
        assert covered == cover, "the desktop did not allow the cover"
        assert not FATAL.search(guest)
        if cover and broken:
            assert run.returncode != 0
        else:
            assert run.returncode == 0, run.stderr[-2000:]
            assert withdrawn == int(cover)

    session(False)
    session(True)
