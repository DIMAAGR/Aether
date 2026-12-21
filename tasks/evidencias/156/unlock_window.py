"""Sample SystemServer only in the window after USER_UNLOCKED (AET-156, build 52).

The interleaved A/B (ab-b50-b52.jsonl) found the shell's Binder calls to
SystemServer slower between user unlock and dispatch on build 52. A 10 s
`sample` of the whole session dilutes a 0.4 s window, so this opens the
Counter once per regime, ABBA by round, takes the guest maps after
StartServices, starts `sample` (1 ms) as soon as SystemServer logs the
USER_UNLOCKED broadcast and keeps it for <seconds>. The output directory of
each capture is readable by `guest_profile.py report`.

With AETHER_UNLOCK_QUIT_MS set, the capture sends SIGQUIT that many ms after
the broadcast instead of sampling, so ART prints the Java stacks (lab only).

usage:
  unlock_window.py <rounds> <seconds> <outdir> <label>=<binary> <label>=<binary>

Only the instrumented session is observed: no desktop capture, no global
events. Run with the Mac idle (windowed sessions).
"""
import os
import runpy
import signal
import shutil
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
PROFILE = runpy.run_path(str(ROOT / "tasks/evidencias/134/guest_profile.py"), run_name="guest_profile")
COUNTER = ["run", "dev.aether.probes.counter", "-l", "--hold", "1"]
WORKSPACE = ROOT / "target/differential"
SERVER = "__hosted linux-launch dex-high-heap"


def newest_session(after):
    found = [p for p in WORKSPACE.glob("activity-*") if p.is_dir() and p.stat().st_mtime >= after]
    return max(found, key=lambda p: p.stat().st_mtime) if found else None


def wait_line(path, marker, deadline):
    offset = 0
    while time.monotonic() < deadline:
        if path.exists():
            with path.open("rb") as f:
                f.seek(offset)
                data = f.read()
            if marker in data:
                return True
            offset += max(0, len(data) - len(marker))
        time.sleep(0.01)
    return False


def capture(binary, seconds, out):
    out.mkdir(parents=True)
    started = time.time()
    with (out / "run.stdout").open("wb") as so, (out / "run.stderr").open("wb") as se:
        child = subprocess.Popen([binary, *COUNTER], cwd=ROOT, stdout=so, stderr=se)
        deadline = time.monotonic() + 60
        session = None
        while session is None and time.monotonic() < deadline:
            session = newest_session(started)
            time.sleep(0.05)
        log = session / "managed.stderr" if session else None
        ok = bool(log) and wait_line(log, b"StartServices took to complete", deadline)
        pid = subprocess.run(["pgrep", "-f", SERVER], capture_output=True, text=True).stdout.split()
        if ok and pid:
            pid = pid[0]
            maps = subprocess.run(["vmmap", "-wide", pid], capture_output=True, text=True)
            (out / "vmmap.txt").write_text(maps.stdout)
            ok = wait_line(log, b"broadcastIntent-0-android.intent.action.USER_UNLOCKED", deadline)
            quit_ms = os.environ.get("AETHER_UNLOCK_QUIT_MS")
            if ok and quit_ms:
                # Lab only: ART's SignalCatcher dumps every Java stack on SIGQUIT.
                time.sleep(int(quit_ms) / 1000)
                os.kill(int(pid), signal.SIGQUIT)
                time.sleep(float(seconds))
            elif ok:
                subprocess.run(["sample", pid, str(seconds), "1", "-file", str(out / "sample.txt")],
                               capture_output=True, check=True)
                late = subprocess.run(["vmmap", "-wide", pid], capture_output=True, text=True)
                (out / "vmmap-late.txt").write_text(late.stdout)
                tables = out / "symbols"
                tables.mkdir()
                with (out / "libs.tsv").open("w") as f:
                    for i, (base, end, path) in enumerate(PROFILE["libraries"](out)):
                        addrs, names = PROFILE["symbols"](path)
                        (tables / f"{i}.tsv").write_text("".join(f"{a:x}\t{n}\n" for a, n in zip(addrs, names)))
                        f.write(f"{base:x}\t{end:x}\t{i}\t{path}\n")
        code = child.wait()
    # Keep the finished session with its capture, never in the workspace root.
    if session is not None and session.is_dir():
        shutil.move(str(session), str(out / session.name))
    (out / "exit.txt").write_text(f"{code} captured={ok}\n")
    return code == 0 and ok


def main():
    rounds, seconds, outdir = int(sys.argv[1]), sys.argv[2], Path(sys.argv[3])
    regimes = [arg.split("=", 1) for arg in sys.argv[4:]]
    outdir.mkdir(parents=True)
    for number in range(rounds):
        order = regimes if number % 2 == 0 else regimes[::-1]
        for label, binary in order:
            ok = capture(binary, seconds, outdir / f"{label}-{number:02d}")
            print(f"{label}-{number:02d} {'ok' if ok else 'FAILED'}", flush=True)


if __name__ == "__main__":
    main()
