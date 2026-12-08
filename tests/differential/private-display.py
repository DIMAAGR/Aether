#!/usr/bin/env python3
"""Verify a session display's identity, exclusive ownership and revocation."""
import argparse
import os
import runpy
import socket
import struct
import subprocess
import sys
from contextlib import ExitStack
from pathlib import Path

HERE = Path(__file__).resolve().parent


def receive(peer, size):
    result = bytearray()
    while len(result) < size:
        chunk = peer.recv(size - len(result))
        if not chunk:
            raise EOFError("display authority disconnected")
        result.extend(chunk)
    return bytes(result)


def describe(peer):
    peer.sendall(bytes([19]))
    status = receive(peer, 1)
    if status == b"\x02":
        return None
    if status != b"\0":
        raise RuntimeError(f"display descriptor status={status.hex()}")
    return struct.unpack("<16sIIII", receive(peer, 32))


def operation(peer, opcode, identity, allowed):
    peer.sendall(bytes([opcode]) + identity)
    assert receive(peer, 1) == bytes([0 if allowed else 2])


def attach(peer):
    peer.settimeout(3)
    peer.sendall(struct.pack("<I", os.getpid()))


def exercise(logs):
    binder = runpy.run_path(str(HERE / "binder-domain.py"))
    driver = runpy.run_path(str(HERE / "art-high-heap-bench.py"))["driver"]()
    with ExitStack() as stack:
        def session(label, roles, owner):
            folder = logs / label
            folder.mkdir(parents=True)
            return binder["domain"](driver, roles, folder, stack, display_owner=owner)[:2]

        denied, peers = session("shell-grant", ["shell"], 0)
        peers[0].close()
        assert denied.wait(timeout=3) != 0
        empty, (ungranted,) = session("no-display", ["system_server"], None)
        attach(ungranted)
        assert describe(ungranted) is None
        ungranted.close()
        assert empty.wait(timeout=3) == 0

        a, (owner, shell, second_system) = session("first", ["system_server", "shell", "system_server"], 0)
        b, (other,) = session("second", ["system_server"], 0)
        for peer in (owner, shell, second_system, other):
            attach(peer)
        first, second = describe(owner), describe(other)
        assert first and second and first[0] != second[0]
        assert first[1:] == second[1:] == (0, 1080, 2400, 420)
        assert describe(shell) is None and describe(second_system) is None
        for wrong in (shell, second_system, other):
            operation(wrong, 20, first[0], False)
            operation(wrong, 21, first[0], False)
        operation(owner, 20, first[0], True)
        operation(owner, 21, first[0], True)
        assert describe(owner) is None
        operation(owner, 20, first[0], False)
        assert describe(other) == second
        for peer in (owner, shell, second_system, other):
            peer.close()
        assert a.wait(timeout=3) == b.wait(timeout=3) == 0
        print("two distinct identities, default ID 0, 1080x2400 at 420 dpi; explicit revoke and normal EOF")

        authority, (peer, observer) = session("abrupt", ["system_server", "system_server"], 0)
        worker = stack.enter_context(subprocess.Popen(
            [sys.executable, __file__, "--worker", str(peer.fileno())], pass_fds=(peer.fileno(),),
            stdin=subprocess.PIPE, stdout=subprocess.PIPE))
        peer.close()
        try:
            identity = bytes.fromhex(worker.stdout.readline().decode().strip())
            assert len(identity) == 16
            worker.kill()
            assert worker.wait(timeout=3) < 0
            attach(observer)
            operation(observer, 20, identity, False)
            assert describe(observer) is None
            observer.close()
            assert authority.wait(timeout=3) == 0
        finally:
            if worker.poll() is None:
                worker.kill()
        print("SIGKILL released the owner; same-role observer could neither recover nor recreate its display")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_mutually_exclusive_group(required=True)
    modes.add_argument("--logs", type=Path)
    modes.add_argument("--worker", type=int)
    args = parser.parse_args()
    if args.worker is None:
        exercise(args.logs)
    else:
        with socket.socket(fileno=args.worker) as peer:
            attach(peer)
            print(describe(peer)[0].hex(), flush=True)
            sys.stdin.buffer.read(1)
