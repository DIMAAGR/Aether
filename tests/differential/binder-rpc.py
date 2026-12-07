#!/usr/bin/env python3
"""Compare the upstream libbinder RPC bootstrap in Android and Aether workers."""
import argparse
import contextlib
import hashlib
from pathlib import Path
import runpy
import socket
import subprocess
import tempfile
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
PROBE = ROOT / "target/differential/aet-029/upstream/binder-rpc"
ORACLE = "binder-rpc: root=found ping=ok result=42 callback=43 cross-session=rejected death=notified shutdown=ok"
ART = runpy.run_path(str(HERE / "art-high-heap-bench.py"))


@contextlib.contextmanager
def server_process(args, logs, **kwargs):
    with (logs / "server.stdout").open("wb") as stdout, (logs / "server.stderr").open("wb") as stderr:
        with subprocess.Popen(args, cwd=ROOT, stdout=stdout, stderr=stderr, **kwargs) as worker:
            try:
                yield worker
            finally:
                if worker.poll() is None:
                    worker.kill()


def check_oracle(logs, client, server):
    if client != 0 or server != 0:
        raise RuntimeError(f"client exit={client}, server exit={server}; see {logs}")
    if ORACLE not in (logs / "client.stdout").read_text().splitlines():
        raise RuntimeError(f"unexpected client result; see {logs}")
    if "binder-rpc: server stopped" not in (logs / "server.stdout").read_text().splitlines():
        raise RuntimeError(f"server did not report shutdown; see {logs}")
    print(f"{logs.name}: {ORACLE}")


def android(logs):
    device = ART["Device"]()
    directory = device.shell("mktemp -d /data/local/tmp/aether-rpc.XXXXXXXX").strip()
    if not directory.startswith("/data/local/tmp/aether-rpc.") or not directory.rsplit(".", 1)[1].isalnum():
        raise RuntimeError("unexpected Android scratch directory")
    binary = directory + "/probe"
    try:
        device.push(PROBE, binary)
        if device.digests([binary])[binary] != hashlib.sha256(PROBE.read_bytes()).hexdigest():
            raise RuntimeError("Android fixture digest differs from the local ELF")
        device.shell(f"chmod 755 {binary}")
        with server_process([*device.adb, "shell", "-T", f"timeout -k 1 25 {binary} server 0"], logs) as server:
            deadline = time.monotonic() + 10
            while True:
                line = next((line for line in (logs / "server.stdout").read_text().splitlines()
                             if line.startswith("binder-rpc: server ready ")), "")
                if line:
                    port = int(line.split()[-1])
                    break
                if server.poll() is not None or time.monotonic() >= deadline:
                    raise RuntimeError(f"Android server failed to start; see {logs}")
                time.sleep(0.025)
            with (logs / "client.stdout").open("wb") as stdout, (logs / "client.stderr").open("wb") as stderr:
                client = subprocess.run([*device.adb, "shell", "-T", f"timeout -k 1 10 {binary} client {port}"],
                                        stdout=stdout, stderr=stderr, timeout=15)
            check_oracle(logs, client.returncode, server.wait(timeout=6))
    finally:
        device.shell(f"rm -rf -- {directory}", check=False)


def aether(logs):
    driver = ART["driver"]()
    with tempfile.TemporaryDirectory(prefix="aet-") as directory, socket.socket(socket.AF_UNIX) as listener, (
        socket.socket(socket.AF_UNIX)
    ) as unauthorized:
        endpoint = str(Path(directory) / "rpc.sock")
        listener.bind(endpoint)
        listener.listen()
        # Queue a peer with the wrong PID first. It never enters the guest's descriptor table.
        unauthorized.connect(endpoint)
        unauthorized.settimeout(10)
        with (logs / "client.stdout").open("wb") as stdout, (logs / "client.stderr").open("wb") as stderr:
            with subprocess.Popen([driver, "linux-launch", "binder-rpc", endpoint],
                                  cwd=ROOT, stdout=stdout, stderr=stderr) as client:
                try:
                    fd = listener.fileno()
                    args = [driver, "linux-launch", "binder-rpc", "listener", str(fd), str(client.pid)]
                    with server_process(args, logs, pass_fds=(fd,)) as server:
                        listener.close()
                        if unauthorized.recv(1):
                            raise RuntimeError("unadmitted peer received a transport byte")
                        check_oracle(logs, client.wait(timeout=12), server.wait(timeout=6))
                finally:
                    if client.poll() is None:
                        client.kill()
    if "linux: nr=242 retorno=0xfffffffffffffff3" not in (logs / "server.stderr").read_text().splitlines():
        raise RuntimeError(f"expected guest EACCES after peer rejection; see {logs}")
    print("aether: unadmitted PID rejected")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--side", required=True, choices=("android", "aether"))
    parser.add_argument("--logs", required=True, type=Path)
    args = parser.parse_args()
    logs = args.logs.resolve()
    logs.mkdir(parents=True)
    digest = hashlib.sha256(PROBE.read_bytes()).hexdigest()
    print(f"ELF sha256={digest}", flush=True)
    (logs / "probe.sha256").write_text(digest + "\n")
    {"android": android, "aether": aether}[args.side](logs)


if __name__ == "__main__":
    main()
