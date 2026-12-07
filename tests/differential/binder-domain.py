#!/usr/bin/env python3
"""Exercise one supervised Binder context across three isolated workers."""
import argparse
from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack, contextmanager
from pathlib import Path
import runpy
import socket
import subprocess
from threading import Barrier
import time

HERE = Path(__file__).resolve().parent
LOCAL = runpy.run_path(str(HERE / "binder-policy.py"))
ROOT = LOCAL["ROOT"]


@contextmanager
def process(command, descriptors, logs, name):
    with (logs / f"{name}.stdout").open("wb") as out, (logs / f"{name}.stderr").open("wb") as err:
        with subprocess.Popen(command, pass_fds=tuple(descriptors), cwd=ROOT, stdin=subprocess.PIPE,
                              stdout=out, stderr=err) as child:
            try:
                yield child
            finally:
                if child.poll() is None:
                    child.kill()
                    child.wait(timeout=3)


def await_line(worker, path, expected):
    deadline = time.monotonic() + 12
    with path.open("r") as log:
        while time.monotonic() < deadline:
            if any(expected in line for line in log):
                return
            if worker.poll() is not None:
                break
            time.sleep(0.025)
    raise RuntimeError(f"expected {expected!r}, exit={worker.poll()}; see {path}")


def check_status(worker, expected, name):
    observed = worker.wait(timeout=12)
    if observed != expected:
        raise RuntimeError(f"{name}: expected exit {expected}, observed {observed}")


def command(driver, endpoint, role, stage):
    fd = endpoint.fileno()
    return [driver, "linux-launch", "binder-remote-context", role, str(fd), stage], [fd]


def exercise(driver, logs, abrupt, overlap):
    logs.mkdir(parents=True)
    with ExitStack() as stack:
        policy, _ = stack.enter_context(LOCAL["authority"]())
        roles = ("servicemanager", "shell", "servicemanager")
        pairs = [socket.socketpair() for _ in roles]
        for server, client in pairs:
            stack.enter_context(server)
            stack.enter_context(client)
        boundaries = [server.fileno() for server, _ in pairs]
        policy_fd = policy.fileno()
        args = [driver, "binder-domain", str(policy_fd)]
        args.extend(f"{fd}:{role}" for fd, role in zip(boundaries, roles))
        broker = stack.enter_context(process(args, [policy_fd, *boundaries], logs, "authority"))
        policy.close()
        for endpoint, _ in pairs:
            endpoint.close()

        owner, observer, successor = [client for _, client in pairs]
        if abrupt:
            fd = owner.fileno()
            args = [driver, "linux-launch", "binder-service-manager", "remote", str(fd)]
            manager = stack.enter_context(process(args, [fd], logs, "owner"))
            readiness = (logs / "owner.stderr", "linux: nr=22 retorno=0x1")
        else:
            args, fds = command(driver, owner, roles[0], "hold")
            manager = stack.enter_context(process(args, fds, logs, "owner"))
            readiness = (logs / "owner.stdout", "binder-uapi: context=held")
        owner.close()

        args, fds = command(driver, successor, roles[2], "armed")
        replacement = stack.enter_context(process(args, fds, logs, "successor"))
        successor.close()
        await_line(replacement, logs / "successor.stdout", "binder-uapi: context=waiting")
        await_line(manager, *readiness)
        overlap.wait()

        args, fds = command(driver, observer, roles[1], "busy")
        peer = stack.enter_context(process(args, fds, logs, "observer"))
        observer.close()
        check_status(peer, 0, "observer")
        if "binder-uapi: context=busy" not in (logs / "observer.stdout").read_text():
            raise RuntimeError(f"observer did not see the occupied context; see {logs}")

        if abrupt:
            manager.kill()
            check_status(manager, -9, "original Service Manager")
            await_line(broker, logs / "authority.stderr", "owner disconnected")
        else:
            manager.stdin.write(b"x")
            manager.stdin.flush()
            check_status(manager, 0, "normal owner")
            if "binder-uapi: context=released" not in (logs / "owner.stdout").read_text():
                raise RuntimeError(f"the first owner failed to release the context; see {logs}")

        replacement.stdin.write(b"x")
        replacement.stdin.flush()
        check_status(replacement, 0, "successor")
        check_status(broker, 0, "context authority")
        if "binder-uapi: context=allow" not in (logs / "successor.stdout").read_text():
            raise RuntimeError(f"replacement did not secure the context; see {logs}")
    print(f"{logs.name}: three workers saw one context; successor acquired it after revocation")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--logs", required=True, type=Path)
    args = parser.parse_args()
    driver = runpy.run_path(str(HERE / "art-high-heap-bench.py"))["driver"]()
    LOCAL["prepare_status"]()
    overlap = Barrier(2, timeout=15)
    with ThreadPoolExecutor(max_workers=2) as jobs:
        normal = jobs.submit(exercise, driver, args.logs / "normal", False, overlap)
        abrupt = jobs.submit(exercise, driver, args.logs / "abrupt", True, overlap)
        normal.result()
        abrupt.result()
    print("binder domains: independent context owners remained active concurrently")


if __name__ == "__main__":
    main()
