"""AET-149 build 38: run the isolation fixture and check what its native code observed.

usage: isolation.py <aether> [--with <fixture>]

The guest library issues raw Linux system calls. Each outcome must be the
reference Android answer for an untrusted app without INTERNET. With
--with, another app runs in a second session at the same time, and both
sessions must finish cleanly.
"""
import pathlib
import re
import subprocess
import sys
import time

EXPECTED = ("isolation: hosts=-2 users=-2 null=0 socket=-13 connect=-13 "
            "parent=-1 data=ok darwin=refused")
PACKAGE = "dev.aether.probes.isolation"
SESSIONS = pathlib.Path("target/differential")
# EX_TEMPFAIL: a locked macOS session revokes the preview. Never a pass and
# never a guest failure.
BLOCKED = 75
LOCKED = []


def launch(aether, fixture, hold):
    return subprocess.Popen([aether, "run", fixture, "-l", "--hold", str(hold)],
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)


def finish(name, process):
    output, _ = process.communicate()
    for line in output.splitlines():
        print(f"[{name}] {line}")
    if process.returncode and "(macOS screen locked)" in output:
        LOCKED.append(name)
    return process.returncode


def main():
    aether = sys.argv[1]
    other = sys.argv[3] if sys.argv[2:3] == ["--with"] else None
    started = time.time()
    peers = []
    if other:
        peers.append((other, launch(aether, other, 4)))
        time.sleep(1)
    probe = launch(aether, "isolation", 4 if other else 1)
    codes = {"isolation": finish("isolation", probe)}
    for name, process in peers:
        codes[name] = finish(name, process)
    print(f"exit codes: {codes}")
    recent = [path for path in SESSIONS.glob("activity-*") if path.stat().st_mtime >= started]
    # The CLI names a locked screen only when the presenter's failure reaches
    # it. The presenter's own line is authoritative.
    if any(codes.values()) and any(
            "screen_locked=1" in log.read_text(errors="replace").splitlines()
            for path in recent for log in path.glob("preview.stdout")):
        LOCKED.append("preview")
    if LOCKED:
        print(f"BLOCKED: macOS screen locked during {LOCKED}")
        raise SystemExit(BLOCKED)
    sessions = [path for path in recent if (path / "activity-probe.stderr").is_file()
                and PACKAGE in (path / "activity-probe.stderr").read_text(errors="replace")]
    if len(sessions) != 1:
        raise SystemExit(f"expected one isolation session, found {sessions}")
    log = (sessions[0] / "activity-probe.stderr").read_text(errors="replace")
    observed = re.findall(r"isolation: .*", log)
    admitted = re.findall(r"native code: (\d+) images admitted in (\d+) us", log)
    refused = "código do pacote com SVC fora do Linux" in log
    print(f"session: {sessions[0]}")
    print(f"observed: {observed}")
    print(f"admission: {admitted} refused-darwin-image: {refused}")
    if any(codes.values()):
        raise SystemExit("a session failed")
    if observed != [EXPECTED] or len(admitted) != 1 or int(admitted[0][0]) < 1 or not refused:
        raise SystemExit("isolation outcome differs from the reference Android answers")
    print("isolation: every guest control matched")


if __name__ == "__main__":
    main()
