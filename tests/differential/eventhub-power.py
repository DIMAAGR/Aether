#!/usr/bin/env python3
"""Check the native assertion through a mediated EventHub wait cycle."""

from contextlib import ExitStack
from pathlib import Path
import runpy
import sys

HERE = Path(__file__).resolve().parent


STAGES = (
    ("armed", 0),
    ("queued", 1),
    ("consumed", 1),
    ("completed", 0),
    ("canceled", 0),
    ("registered pending", 1),
    ("epoll closed", 0),
    ("inotify canceled", 1),
)


def exercise(logs, binder, observe, driver, termination):
    logs.mkdir()
    devices = logs / "dev"
    devices.mkdir(mode=0o700)
    stages = STAGES if termination == "worker-death" else STAGES[:2]
    with ExitStack() as stack:
        broker, (channel,), _ = binder["domain"](driver, ("system_server",), logs, stack)
        fd = channel.fileno()
        worker = stack.enter_context(binder["process"](
            [driver, "linux-launch", "eventhub-power-probe", "system_server", str(fd), devices],
            [fd], logs, "eventhub"))
        channel.close()
        for index, (name, count) in enumerate(stages):
            binder["await_line"](worker, logs / "eventhub.stdout", f"EventHub {name}")
            print(f"EventHub {name}", flush=True)
            observe(broker.pid, count)
            if index + 1 < len(stages):
                worker.stdin.write(b"G")
                worker.stdin.flush()
        if termination == "authority-death":
            broker.kill()
            binder["check_status"](broker, -9, "session authority")
            assert worker.poll() is None
        else:
            if termination == "worker-death":
                worker.kill()
                binder["check_status"](worker, -9, "EventHub worker")
            else:
                worker.stdin.write(b"X")
                worker.stdin.flush()
                binder["check_status"](worker, 1, "EventHub worker")
            binder["check_status"](broker, 0, "session authority")
        observe(broker.pid, 0)
    print(f"EventHub {termination} released the pending idle-sleep assertion")


def main(logs):
    logs.mkdir()
    binder = runpy.run_path(str(HERE / "binder-domain.py"))
    files = runpy.run_path(str(HERE / "file-observer.py"))
    observe = runpy.run_path(str(HERE / "suspend-blocker.py"))["observe"]
    files["build"]("device-root.c", files["DEVICE_PROBE"])
    driver = runpy.run_path(str(HERE / "art-high-heap-bench.py"))["driver"]()
    for termination in ("worker-death", "worker-failure", "authority-death"):
        exercise(logs / termination, binder, observe, driver, termination)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("usage: eventhub-power.py NEW_LOG_DIRECTORY")
    main(Path(sys.argv[1]).resolve())
