"""Exercise the release CLI against an existing batch. Optional paired inspect timings."""
import argparse
import json
import tempfile
import fcntl
import os
import pty
import select
import signal
import statistics
import struct
import subprocess
import termios
import time
from pathlib import Path

CLI = "target/release/aether"


def screen(master, needle):
    data = bytearray()
    until = time.monotonic() + 6
    while time.monotonic() < until:
        if select.select([master], [], [], .1)[0]:
            chunk = os.read(master, 65536)
            if b"\033[6n" in chunk:
                os.write(master, b"\033[1;1R")
            data.extend(chunk)
            if needle in data:
                return
    raise AssertionError((needle, data[-500:]))


def inspect(apk):
    start = time.monotonic_ns()
    subprocess.run([CLI, "inspect", apk], check=True)
    return (time.monotonic_ns() - start) / 1e6


def session(batch, mode, apk=None):
    master, slave = pty.openpty()
    old = termios.tcgetattr(slave)
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 36, 146, 0, 0))
    start = time.monotonic()
    proc = subprocess.Popen([CLI, "dashboard", "--run", batch, *mode],
                            stdin=slave, stdout=slave, stderr=slave, env=dict(os.environ, TERM="xterm-256color"))
    try:
        screen(master, b"Aether")
        print("start_ms", 1000 * (time.monotonic() - start), mode, flush=True)
        if apk:
            while select.select([master], [], [], .2)[0]:
                os.read(master, 65536)
            subprocess.run(["ps", "-o", "pid,rss,time,%cpu", "-p", str(proc.pid)], check=True)
            subprocess.run(["vmmap", "-summary", str(proc.pid)], timeout=10)
            time.sleep(16)
            subprocess.run(["ps", "-o", "pid,rss,time,%cpu", "-p", str(proc.pid)], check=True)
            return [inspect(apk) for _ in range(10)]
        os.write(master, b"2")
        screen(master, b"Tests")
        os.write(master, b"6g")
        screen(master, b"falhas por causa")
        os.write(master, b"g7")
        screen(master, b"Runtime")
        os.write(master, b"?")
        screen(master, b"Ctrl+P")
        os.write(master, b"\033")
        time.sleep(.1)
        if mode:
            proc.send_signal(signal.SIGTERM)
    finally:
        if not mode:
            os.write(master, b"q")
        try:
            until = time.monotonic() + 4
            while proc.poll() is None and time.monotonic() < until:
                if select.select([master], [], [], .02)[0]:
                    os.read(master, 65536)
            assert proc.wait(timeout=.1) == 0
            assert termios.tcgetattr(slave) == old
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait()
            os.close(slave)
            os.close(master)


def hangup(batch):
    master, slave = pty.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 36, 146, 0, 0))
    proc = subprocess.Popen([CLI, "dashboard", "--run", batch], stdin=slave,
                            stdout=slave, stderr=slave, env=dict(os.environ, TERM="xterm-256color"))
    os.close(slave)
    try:
        screen(master, b"build ")
        time.sleep(.2)
        os.close(master)
        master = None
        assert proc.wait(timeout=3) in (0, 1)
    finally:
        if master is not None:
            os.close(master)
        if proc.poll() is None:
            proc.kill()
            proc.wait()


def live_updates():
    binary = Path(CLI).resolve().with_name("aether-dashboard")
    with tempfile.TemporaryDirectory() as work:
        root = Path(work) / "target/differential/suites/m06"
        first = root / "20261217-000000-aaaaaaaaaa"
        first.mkdir(parents=True)
        (first / "events.jsonl").write_text(json.dumps(dict(done=True, exit=0, elapsed=4)) + "\n")
        master, slave = pty.openpty()
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 36, 146, 0, 0))
        proc = subprocess.Popen([binary, "--tab", "Tests"], cwd=work, stdin=slave,
                                stdout=slave, stderr=slave, env=dict(os.environ, TERM="xterm-256color"))
        try:
            screen(master, b"aaaaaaaaaa")
            second = root / "20261217-000001-bbbbbbbbbb"
            second.mkdir()
            with (second / "events.jsonl").open("a") as stream:
                def emit(**event):
                    print(json.dumps(event), file=stream, flush=True)
                emit(name="tick", number=1, component="Timer", contract="LiveProbe",
                     status="RUNNING", elapsed=1)
                screen(master, b"LiveProbe")
                # No input and no new events. The timer alone must redraw.
                while select.select([master], [], [], .05)[0]:
                    os.read(master, 65536)
                assert select.select([master], [], [], 2)[0], "timer did not redraw"
                assert any(chr(b).isdigit() for b in os.read(master, 65536))
                (second / "tick").mkdir()
                with (second / "tick/tests.jsonl").open("a") as children:
                    for index, test in enumerate(("ChildAlpha", "SecondItem"), 1):
                        print(json.dumps(dict(number=index, test=test, status="APPROVED")),
                              file=children, flush=True)
                        screen(master, test.encode())
                emit(name="tick", status="FAILED", seconds=2.5, reason="FinalProbe", elapsed=3.5)
                emit(done=True, exit=1, elapsed=3.5)
                screen(master, b"FinalProbe")
            os.write(master, b"h")
            screen(master, b"Campanhas")
            third = root / "20261217-000002-cccccccccc"
            third.mkdir()
            (third / "events.jsonl").write_text(json.dumps(dict(
                name="fresh", number=2, component="Group", contract="NEXTBATCH",
                status="APPROVED", seconds=1, elapsed=1)) + "\n" +
                json.dumps(dict(done=True, exit=0, elapsed=1)) + "\n")
            screen(master, b"cccccccccc")
            os.write(master, b"\r")
            screen(master, b"Lote fixado")
            os.write(master, b"a")
            # Use different cells than LiveProbe. Ratatui skips unchanged letters.
            screen(master, b"NEXTBATCH")
            os.write(master, b"h")
            screen(master, b"Campanhas")
            os.write(master, b"\r")
            screen(master, b"NEXTBATCH")
            fourth = root / "20261217-000003-dddddddddd"
            fourth.mkdir()
            (fourth / "events.jsonl").write_text(json.dumps(dict(
                name="last", number=3, component="Other", contract="fourthcase",
                status="APPROVED", seconds=1, elapsed=1)) + "\n" +
                json.dumps(dict(done=True, exit=0, elapsed=1)) + "\n")
            screen(master, b"fourthcase")
            os.write(master, b"q")
            assert proc.wait(timeout=3) == 0
            print("live updates ok")
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait()
            os.close(slave)
            os.close(master)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("batch")
    parser.add_argument("--inspect", type=Path)
    # The CLI starts the dashboard of the checkout that built it. Another
    # worktree names its own dashboard, which takes the same command.
    parser.add_argument("--cli", default=CLI)
    args = parser.parse_args()
    CLI = args.cli
    for mode in ([], ["--compact"], ["--inline"]):
        session(args.batch, mode)
    hangup(args.batch)
    live_updates()
    if args.inspect:
        closed = [inspect(args.inspect) for _ in range(5)]
        opened = session(args.batch, [], args.inspect)
        closed.extend(inspect(args.inspect) for _ in range(5))
        for label, values in (("closed", closed), ("open", opened)):
            print(label, values, statistics.median(values))
