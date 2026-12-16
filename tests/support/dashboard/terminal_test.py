"""Exercise the release CLI against an existing batch. Optional paired inspect timings."""
import argparse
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


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("batch")
    parser.add_argument("--inspect", type=Path)
    args = parser.parse_args()
    for mode in ([], ["--compact"], ["--inline"]):
        session(args.batch, mode)
    if args.inspect:
        closed = [inspect(args.inspect) for _ in range(5)]
        opened = session(args.batch, [], args.inspect)
        closed.extend(inspect(args.inspect) for _ in range(5))
        for label, values in (("closed", closed), ("open", opened)):
            print(label, values, statistics.median(values))
