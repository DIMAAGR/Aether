#!/usr/bin/env python3
"""Observe only this fixture's native assertions in pmset."""
import argparse
import os
import re
import runpy
import struct
import subprocess
import time
from contextlib import ExitStack
from pathlib import Path

HERE = Path(__file__).resolve().parent


def assertions(pid):
    output = subprocess.check_output(["/usr/bin/pmset", "-g", "assertions"], text=True, timeout=2)
    rows = [line for line in output.splitlines()
            if f"pid {pid}(" in line and "Aether SystemServer partial wake lock" in line]
    ids = []
    for line in rows:
        match = re.search(r"\[(0x[0-9a-fA-F]+)\].*\bPreventUserIdleSystemSleep\b", line)
        if not match:
            raise RuntimeError(f"unexpected native assertion {line}")
        ids.append(match.group(1))
    return ids


def observe(pid, count):
    deadline = time.monotonic() + 2
    while True:
        ids = assertions(pid)
        if len(ids) == count:
            print(f"pmset pid={pid} partial={ids}", flush=True)
            return ids
        if time.monotonic() >= deadline:
            raise RuntimeError(f"expected {count} idle assertions for pid {pid}, observed {ids}")
        time.sleep(.025)


def request(peer, acquire, name, expected=0):
    peer.sendall(bytes([15 if acquire else 16, len(name)]) + name)
    result = peer.recv(1)
    if result != bytes([expected]):
        raise RuntimeError(f"request {name!r} acquire={acquire} returned {result!r}, expected {expected}")


def exercise(logs):
    binder = runpy.run_path(str(HERE / "binder-domain.py"))
    driver = runpy.run_path(str(HERE / "art-high-heap-bench.py"))["driver"]()
    with ExitStack() as stack:
        def domain(label, roles):
            folder = logs / label
            folder.mkdir(parents=True)
            broker, peers, _ = binder["domain"](driver, roles, folder, stack)
            for peer in peers:
                peer.settimeout(2)
                peer.sendall(struct.pack("<I", os.getpid()))
            return broker, peers

        a, (owner, same_session, shell) = domain("first", ("system_server", "system_server", "shell"))
        b, (other,) = domain("second", ("system_server",))
        observe(a.pid, 0)
        request(shell, True, b"shared", expected=2)
        request(owner, True, b"bad\0name", expected=5)
        request(owner, True, b"", expected=5)
        observe(a.pid, 0)
        request(owner, True, b"shared")
        first = observe(a.pid, 1)
        request(owner, True, b"shared")
        request(owner, True, b"second")
        request(same_session, False, b"shared", expected=5)
        assert observe(a.pid, 1) == first
        request(other, True, b"shared")
        second = observe(b.pid, 1)
        request(owner, False, b"shared")
        request(owner, False, b"shared", expected=5)
        assert observe(a.pid, 1) == first
        # The autosuspend lockout is an independent, idempotent partial lease.
        def autosuspend(peer, enable, status=0):
            peer.sendall(bytes([18 if enable else 17, 0]))
            if peer.recv(1) != bytes([status]):
                raise RuntimeError("unexpected autosuspend result")
        autosuspend(shell, False, 2)
        autosuspend(owner, False)
        autosuspend(owner, False)
        request(owner, False, b"second")
        assert observe(a.pid, 1) == first
        autosuspend(same_session, True)
        assert observe(a.pid, 1) == first
        autosuspend(owner, True)
        autosuspend(owner, True)
        observe(a.pid, 0)
        request(same_session, True, b"shared")
        observe(a.pid, 1)
        # A truncated frame after a successful acquisition exercises unwind/EOF.
        same_session.sendall(bytes([15, 6, 65]))
        same_session.close()
        observe(a.pid, 0)
        assert observe(b.pid, 1) == second
        owner.close()
        shell.close()
        if a.wait(timeout=3) == 0:
            raise RuntimeError("truncated frame unexpectedly accepted")
        # SIGKILL of the native owner exercises Darwin's process-death cleanup.
        b.kill()
        b.wait(timeout=2)
        observe(b.pid, 0)
        other.close()
    print("shell denied, duplicate/overlap aggregated, partial failure and process death revoked")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--logs", required=True, type=Path)
    exercise(parser.parse_args().logs)
