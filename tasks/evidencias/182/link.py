"""Open one installed app with different recorded choices and compare the answers.

link.py <aether> <apk> <asked> <permission>...
<asked> is how many permissions the app requests in its first request.
The HOME is private and disposable. Each window opens after the Mac has been
idle. A fatal line in the logs fails the case whatever the exit code is.
"""
import fcntl, json, os, re, subprocess, sys, tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tasks/evidencias/172"))
from idle import wait_idle

cli, apk, asked = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), sys.argv[4:]
LOGS = ROOT / "target/differential"
FATAL = re.compile(r"SIGABRT|Fatal signal|FATAL EXCEPTION|JNI DETECTED ERROR|Exception in thread")
failed = []


def session(case, granted, answer, action=None, damaged=False):
    """One first opening of a new installation, so that every case starts equal."""
    with tempfile.TemporaryDirectory(prefix="aether-link-") as home:
        home = Path(home).resolve()
        env = dict(os.environ, HOME=str(home))
        env.setdefault("ANDROID_HOME", str(Path.home() / "Library/Android/sdk"))

        def aether(*args):
            return subprocess.run([cli, *args], env=env, capture_output=True, text=True, errors="replace", timeout=90)

        done = aether("install", apk)
        assert done.returncode == 0, done.stderr
        [folder] = (home / "Library/Application Support/Aether/Applications").glob("*.aet")
        if action:
            done = aether("permission", action, folder.stem, *asked)
            assert done.returncode == 0, done.stderr
        if damaged:
            with (folder / "permissions-v1").open("a") as file:
                file.write("x\n")
        wait_idle(15, 1800)
        before = set(LOGS.glob("activity-*"))
        # One test window at a time on this Mac. Another one would take the focus.
        with open("/private/tmp/aether-window.lock", "w") as turn:
            fcntl.flock(turn, fcntl.LOCK_EX)
            run = aether("run", folder, "--regime", "quickcore", "--hold", "5", "-l")
    fatal, frames, evidence = [], 0, []
    for path in set(LOGS.glob("activity-*")) - before:
        evidence.append(path.name)
        (path / "session.stderr").write_text(run.stderr)
        guest = path / "activity-probe.stderr"
        lines = guest.read_text(errors="replace").splitlines() if guest.exists() else []
        for i, line in enumerate(lines):
            if FATAL.search(line):
                fatal += [text.strip()[:220] for text in lines[i:i + 14]]
        shown = path / "preview.stdout"
        frames += len(re.findall("^presented=", shown.read_text(errors="replace"), re.M)) if shown.exists() else 0
    applied = re.search(r"(\d+) de runtime permitidas", run.stdout)
    row = {"case": case, "exit": run.returncode, "applied": applied and int(applied[1]), "frames": frames,
           "answers": sorted(set(re.findall(r"granted \d+ of \d+", run.stderr))),
           "said_damaged": "ilegíveis" in run.stderr, "fatal": fatal[:14],
           "refused": [line[:200] for line in run.stderr.splitlines() if "provider" in line][:3],
           "error": run.stderr.strip().splitlines()[-2:] if run.returncode else [], "evidence": evidence}
    ok = (run.returncode == 0 and row["applied"] == granted and row["answers"] == answer and frames
          and not fatal and row["said_damaged"] == damaged)
    row["result"] = "pass" if ok else "FAIL"
    failed.extend([] if ok else [case])
    print(json.dumps(row, ensure_ascii=False, indent=1), flush=True)


none = [f"granted 0 of {sys.argv[3]}"]
session("undecided", 0, none)
session("deny", 0, none, "deny")
session("damaged allow", 0, none, "allow", damaged=True)
# An app that already holds the access does not ask for it.
session("allow", len(asked), [], "allow")
print("link:", "ok" if not failed else f"failed {failed}")
sys.exit(bool(failed))
