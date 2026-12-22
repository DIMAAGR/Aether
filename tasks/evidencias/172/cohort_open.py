"""Open external APKs once each in a disposable HOME and name the first cause.

cohort_open.py <aether> <apk>...
Survey only: a session that opens is not a compatibility claim. Graphical
sessions run one at a time, each after the Mac has been idle. The user's installation is never read or written.
"""
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time

from idle import wait_idle

cli = Path(sys.argv[1]).resolve()
root = Path(__file__).resolve().parents[3]
logs = root / "target/differential"
FATAL = re.compile(r"SIGABRT|Fatal signal|FATAL EXCEPTION|JNI DETECTED ERROR|Exception in thread")
REFUSED = re.compile(r"refus|unsupported|reject|denied by|not published|unanswered|recus", re.I)


def text(path):
    return path.read_text(errors="replace") if path.exists() else ""


for apk in map(Path, sys.argv[2:]):
    row = {"apk": apk.name}
    with tempfile.TemporaryDirectory(prefix="aether-cohort-") as tmp:
        home = Path(tmp).resolve()
        env = dict(os.environ, HOME=str(home))
        env.setdefault("ANDROID_HOME", str(Path.home() / "Library/Android/sdk"))
        done = subprocess.run([cli, "install", "--yes", apk.resolve()], env=env, capture_output=True, text=True, errors="replace")
        folders = list((home / "Library/Application Support/Aether/Applications").glob("*.aet"))
        if done.returncode or len(folders) != 1:
            print(json.dumps(row | {"stage": "install", "exit": done.returncode, "error": done.stderr[-400:]}, ensure_ascii=False), flush=True)
            continue
        wait_idle(15, 1800)
        before = set(logs.glob("activity-*"))
        start = time.monotonic()
        try:
            run = subprocess.run([cli, "run", folders[0], "--regime", "quickcore", "--hold", "3", "-l"], env=env,
                                 capture_output=True, text=True, errors="replace", timeout=45)
            row |= {"exit": run.returncode, "error": run.stderr.strip().splitlines()[-1:]}
        except subprocess.TimeoutExpired:
            row |= {"exit": "timeout"}
            run = None
        row["seconds"] = round(time.monotonic() - start, 1)
        for path in set(logs.glob("activity-*")) - before:
            guest = text(path / "activity-probe.stderr").splitlines()
            row["evidence"] = path.name
            if run:  # the session broker reports here, not in the guest log
                (path / "session.stderr").write_text(run.stderr)
            row["frames"] = len(re.findall("^presented=", text(path / "preview.stdout"), re.M))
            hit = next((i for i, line in enumerate(guest) if FATAL.search(line)), None)
            if hit is not None:
                row["fatal"] = [line.strip()[:230] for line in guest[hit:hit + 60]
                                if "Exception" in line or "Error" in line or FATAL.search(line)][:6]
                row["at"] = [line.strip()[:150] for line in guest[hit:hit + 60] if re.search(r"\sat ", line)][:7]
        if run:
            row["refused"] = list(dict.fromkeys(line[:200] for line in run.stderr.splitlines() if REFUSED.search(line)))[-5:]
    print(json.dumps(row, ensure_ascii=False, indent=1), flush=True)
