#!/usr/bin/env python3
"""Exercise the pinned libsepol evaluator over a private supervisor socketpair."""
from contextlib import contextmanager
from pathlib import Path
import socket
import subprocess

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


def main():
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


if __name__ == "__main__":
    main()
