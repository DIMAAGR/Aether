#!/usr/bin/env python3
"""Exercise the pinned libsepol evaluator over a private supervisor socketpair."""
import argparse
from contextlib import contextmanager
from pathlib import Path
import runpy
import socket
import struct
import subprocess
import threading
import time

ROOT = Path(__file__).resolve().parents[2]
WORK = ROOT / "target/differential/aet-029/uapi/source"
ACTIVITY = next(line.split()[1] for line in (WORK / "policy/plat_service_contexts").read_text().splitlines()
                if line.split()[:1] == ["activity"])


@contextmanager
def authority():
    parent, child = socket.socketpair()
    with parent, child:
        parent.settimeout(3)
        command = [WORK / "check-policy", WORK / "policy/precompiled_sepolicy", "--socket",
                   str(child.fileno())]
        with subprocess.Popen(command, pass_fds=(child.fileno(),), cwd=ROOT) as worker:
            child.close()
            try:
                yield parent, worker
            finally:
                parent.close()
                try:
                    worker.wait(timeout=3)
                except subprocess.TimeoutExpired:
                    worker.kill()
                    raise


def decide(channel, message):
    channel.sendall(len(message).to_bytes(2, "little") + message)
    return channel.recv(1)


def expect(channel, message, result):
    observed = decide(channel, message.encode("ascii"))
    if observed != bytes([result]):
        raise RuntimeError(f"policy response {observed.hex()} for {message!r}; expected {result}")


def context_control(driver, channel, principal, expected):
    fd = channel.fileno()
    command = [driver, "linux-launch", "binder-context", principal, str(fd), expected]
    result = subprocess.run(command, pass_fds=(fd,), cwd=ROOT, timeout=15)
    if result.returncode != 0:
        raise RuntimeError(f"Binder context {principal}/{expected} exit={result.returncode}")


def check_context():
    driver = runpy.run_path(str(ROOT / "tests/differential/art-high-heap-bench.py"))["driver"]()
    with authority() as (channel, _):
        context_control(driver, channel, "servicemanager", "allow")
    with authority() as (channel, _):
        context_control(driver, channel, "shell", "deny")
    channel, absent = socket.socketpair()
    with channel, absent:
        def disconnect():
            absent.settimeout(5)
            absent.recv(1024)
            absent.shutdown(socket.SHUT_RDWR)

        revoker = threading.Thread(target=disconnect)
        revoker.start()
        try:
            context_control(driver, channel, "servicemanager", "error")
        finally:
            revoker.join()


def observe_manager(command, fd, logs):
    logs.mkdir(parents=True)
    out_path = logs / "manager.stdout"
    trace_path = logs / "manager.stderr"
    with out_path.open("wb") as out, trace_path.open("wb") as trace, trace_path.open("r") as inspect:
        with subprocess.Popen(command, pass_fds=(fd,), cwd=ROOT, stdout=out, stderr=trace) as manager:
            seen = set()
            deadline = time.monotonic() + 12
            missing_endpoint = "linux: nr=203 retorno=0xfffffffffffffffe"
            event = "linux: nr=22 retorno=0x1"
            tick = "linux: nr=63 retorno=0x8"
            try:
                while time.monotonic() < deadline and manager.poll() is None:
                    for line in inspect:
                        if line.strip() == missing_endpoint:
                            seen.add("property-unavailable")
                        if line.strip() == event:
                            seen.add("event")
                        if line.strip() == tick and "event" in seen:
                            seen.add("timer")
                    if seen == {"property-unavailable", "event", "timer"}:
                        print("binder service manager: looper dispatched a native timer; property endpoint absent")
                        return 0
                    time.sleep(0.03)
                print(f"binder service manager: observation failed, exit={manager.poll()}, seen={sorted(seen)}")
                return 1
            finally:
                if manager.poll() is None:
                    manager.terminate()
                    try:
                        manager.wait(timeout=2)
                    except subprocess.TimeoutExpired:
                        manager.kill()


def prepare_status():
    mount = WORK.parent / "selinux-projection/sys/fs/selinux"
    # Status format v1. The authority uses this enforcing, immutable policy.
    payload = struct.pack("<5I", 1, 0, 1, 0, 1)
    (mount / "status").write_bytes(payload.ljust(16384, b"\0"))


def start_manager(logs):
    driver = runpy.run_path(str(ROOT / "tests/differential/art-high-heap-bench.py"))["driver"]()
    prepare_status()
    with authority() as (channel, _):
        fd = channel.fileno()
        command = [driver, "linux-launch", "binder-service-manager", str(fd)]
        if logs is not None:
            return observe_manager(command, fd, logs)
        return subprocess.run(command, pass_fds=(fd,), cwd=ROOT, timeout=15).returncode


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--service-manager", action="store_true")
    mode.add_argument("--system-server-properties", action="store_true")
    mode.add_argument("--apex-service", action="store_true")
    parser.add_argument("--observe-loop", type=Path)
    args = parser.parse_args()
    if args.service_manager:
        raise SystemExit(start_manager(args.observe_loop))
    if args.observe_loop is not None:
        parser.error("--observe-loop requires --service-manager")
    if args.apex_service:
        contexts = WORK / "policy/plat_service_contexts"
        apex = next(line.split()[1] for line in contexts.read_text().splitlines()
                    if line.split()[:1] == ["apexservice"])
        with authority() as (channel, worker):
            for principal, operation, allowed in (
                ("apexd", "add", 1),
                ("system_server", "add", 0),
                ("system_server", "find", 1),
                ("shell", "find", 0),
            ):
                expect(channel, f"u:r:{principal}:s0 {apex} service_manager {operation}", allowed)
            expect(channel, "u:r:system_server:s0 u:r:apexd:s0 binder call", 1)
        if worker.returncode != 0:
            raise RuntimeError("APEX service policy authority failed during cleanup")
        print("APEX service policy: apexd can register, system_server can find and call, shell cannot find")
        return
    if args.system_server_properties:
        with authority() as (channel, worker):
            for context in ("system_prop", "dalvik_runtime_prop", "binder_cache_system_server_prop"):
                target = f"u:object_r:{context}:s0 property_service set"
                expect(channel, f"u:r:system_server:s0 {target}", 1)
                expect(channel, f"u:r:shell:s0 {target}", 0)
        if worker.returncode != 0:
            raise RuntimeError("property policy authority failed during cleanup")
        print("property policy: system_server allowed and shell denied in all tested reference contexts")
        return
    with authority() as (first, first_worker), authority() as (second, second_worker):
        expect(first, f"u:r:shell:s0 {ACTIVITY} service_manager find", 1)
        expect(second, f"u:r:shell:s0 {ACTIVITY} service_manager add", 0)
        expect(first, f"u:r:absent_domain:s0 {ACTIVITY} service_manager find", 2)
        expect(first, f"u:r:shell:s0 {ACTIVITY} service_manager find overflow", 2)
        expect(second, f"u:r:shell:s0 {ACTIVITY} unrecognized_class find", 2)
        expect(second, f"u:r:shell:s0 {ACTIVITY} service_manager unrecognized_permission", 2)
        expect(second, "u:r:servicemanager:s0 u:r:servicemanager:s0 binder set_context_mgr", 1)
        expect(first, "u:r:shell:s0 u:r:shell:s0 binder set_context_mgr", 0)
        # A request larger than the wire limit terminates only its own authority.
        first.sendall((1024).to_bytes(2, "little"))
        if first.recv(1) or first_worker.wait(timeout=3) != 9:
            raise RuntimeError("oversized policy request was not rejected")
        expect(second, f"u:r:system_server:s0 {ACTIVITY} service_manager add", 1)
    if second_worker.returncode != 0:
        raise RuntimeError(f"policy authority failed during cleanup: {second_worker.returncode}")
    print("binder policy: allow, deny, invalid, isolated channel failure and teardown confirmed")
    check_context()


if __name__ == "__main__":
    main()
