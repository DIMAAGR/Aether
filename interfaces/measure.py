#!/usr/bin/env python3
"""Consumption of the administrative interfaces at rest, one page at a time.

    measure.py studio|tui CHECKOUT [--seconds 20] [--rounds 3] [--page NAME]

Each page runs in a process of its own, so a page never inherits what another
one acquired. Prints one JSON line per round. Build the release binaries and
the `usage` example of interfaces/admin first. The load average goes with each
line, because a busy Mac changes the wakeups and the CPU time. `sessions`
counts the runtime commands alive during the round: a page that shows a live
session samples it, so only lines with zero describe rest. `input` tells if the
person used the mouse or the keyboard, since a pointer over the window redraws it.
"""
import argparse
import fcntl
import json
import os
import pathlib
import pty
import re
import struct
import subprocess
import tempfile
import termios
import threading
import time

ROOT = pathlib.Path(__file__).resolve().parent.parent
STUDIO = ("overview qgk graphics diagnostics applications tests performance benchmarks runtime environments "
          "compatibility logs roadmap tasks releases documentation settings").split()
TUI = "overview tests apps performance tasks logs runtime".split()


def studio(page, checkout, scratch):
    env = dict(os.environ, AETHER_STUDIO_SETTINGS=str(scratch / "settings.json"))
    return subprocess.Popen(
        [ROOT / "target/release/aether-studio", "--workspace", checkout, "--page", page,
         "--size", "1440x1024", "--appearance", "dark", "--background"], env=env), lambda: None


def tui(page, checkout, scratch):
    host, guest = pty.openpty()
    fcntl.ioctl(guest, termios.TIOCSWINSZ, struct.pack("HHHH", 44, 160, 0, 0))
    process = subprocess.Popen(
        [ROOT / "target/release/aether-dashboard"], cwd=checkout, stdin=guest, stdout=guest,
        stderr=guest, env=dict(os.environ, TERM="xterm-256color"))
    os.close(guest)

    def drain():
        try:
            while os.read(host, 1 << 16):
                pass
        except OSError:
            pass
    threading.Thread(target=drain, daemon=True).start()
    time.sleep(1)
    os.write(host, str(TUI.index(page) + 1).encode())
    return process, lambda: os.close(host)


def sessions():
    return len(subprocess.run(["pgrep", "-f", "release/aether run"], capture_output=True, text=True).stdout.split())


def quiet():
    "Seconds since the last mouse or keyboard event."
    out = subprocess.run(["ioreg", "-c", "IOHIDSystem", "-d", "4"], capture_output=True, text=True).stdout
    return int(re.search(r'"HIDIdleTime" = (\d+)', out).group(1)) / 1e9


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("interface", choices=["studio", "tui"])
    ap.add_argument("checkout")
    ap.add_argument("--seconds", type=float, default=20)
    ap.add_argument("--warmup", type=float, default=5)
    ap.add_argument("--rounds", type=int, default=3)
    ap.add_argument("--page", action="append")
    a = ap.parse_args()
    start = {"studio": studio, "tui": tui}[a.interface]
    pages = a.page or {"studio": STUDIO, "tui": TUI}[a.interface]
    meter = ROOT / "target/release/examples/usage"
    with tempfile.TemporaryDirectory() as scratch:
        for n in range(a.rounds):
            for page in pages:
                live = sessions()
                process, close = start(page, a.checkout, pathlib.Path(scratch))
                try:
                    out = subprocess.run([meter, str(process.pid), str(a.warmup), str(a.seconds)],
                                         capture_output=True, text=True, check=True).stdout
                finally:
                    process.terminate()
                    process.wait(10)
                    close()
                print(json.dumps({"interface": a.interface, "page": page, "round": n + 1,
                                  "load": round(os.getloadavg()[0], 2),
                                  "sessions": max(live, sessions()),
                                  "input": quiet() < a.seconds, **json.loads(out)}), flush=True)


if __name__ == "__main__":
    main()
