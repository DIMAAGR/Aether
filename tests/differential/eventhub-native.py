#!/usr/bin/env python3
"""Run the same EventHub constructor, wake and destructor on Android and Aether."""

from contextlib import ExitStack
from hashlib import sha256
from pathlib import Path
import runpy
import subprocess
import sys
from uuid import uuid4

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
WORK = ROOT / "target/differential/aet-030-input-upstream"
PROJECTION = WORK / "reader-projection"
HOST_CRYPTO = ROOT / "target/differential/aet-031-fips/hosted-libcrypto.so"
MARKERS = (
    "constructor returned",
    "scan found the virtual keyboard",
    "wake notified",
    "destructor returned",
)


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def publish_reference(bridge):
    lock = (HERE / "eventhub-native.lock").read_text()
    for row in lock.splitlines():
        kind, guest, expected = row.split()
        if kind != "file":
            continue
        local = PROJECTION / guest.lstrip("/")
        if local.is_file() and digest(local) == expected:
            continue
        local.parent.mkdir(parents=True, exist_ok=True)
        incoming = local.with_suffix(f".{uuid4().hex}.incoming")
        try:
            if guest == "/system/lib64/libcrypto.so":
                if not HOST_CRYPTO.is_file() or digest(HOST_CRYPTO) != expected:
                    raise RuntimeError("The validated AET-031 hosted BoringSSL is required")
                subprocess.run(["cp", "-c", HOST_CRYPTO, incoming], check=True)
            else:
                subprocess.run([*bridge, "pull", guest, incoming], check=True)
            if digest(incoming) != expected:
                raise RuntimeError(f"Unexpected ELF digest for {guest}")
            incoming.replace(local)
        finally:
            incoming.unlink(missing_ok=True)
    (PROJECTION / "manifest.txt").write_text(lock)


def android(bridge, probe):
    guest = f"/data/local/tmp/aether-eventhub-{uuid4().hex}"
    subprocess.run([*bridge, "push", probe, guest], check=True)
    try:
        command = f"chmod 700 {guest} && sha256sum {guest} && su 0 {guest}"
        output = subprocess.check_output([*bridge, "shell", "-T", command], text=True, timeout=15)
        print(output, end="", flush=True)
        assert output.splitlines() == [
            f"{digest(probe)}  {guest}",
            *(f"EventHub original: {name}" for name in MARKERS),
        ]
    finally:
        subprocess.run([*bridge, "shell", "rm", "-f", guest], check=True)


def aether(logs):
    binder = runpy.run_path(str(HERE / "binder-domain.py"))
    driver = runpy.run_path(str(HERE / "art-high-heap-bench.py"))["driver"]()
    observe = runpy.run_path(str(HERE / "suspend-blocker.py"))["observe"]
    devices = logs / "dev"
    devices.mkdir(mode=0o700)
    with ExitStack() as stack:
        broker, (channel,), _ = binder["domain"](driver, ("system_server",), logs, stack)
        fd = channel.fileno()
        worker = stack.enter_context(binder["process"](
            [driver, "linux-launch", "eventhub-native-probe", "system_server", str(fd), devices],
            [fd], logs, "eventhub"))
        channel.close()
        for name, count in zip(MARKERS, (0, 0, 1, 0), strict=True):
            marker = f"EventHub original: {name}"
            binder["await_line"](worker, logs / "eventhub.stdout", marker)
            print(marker, flush=True)
            observe(broker.pid, count)
            worker.stdin.write(b"G")
            worker.stdin.flush()
        binder["check_status"](worker, 0, "EventHub")
        binder["check_status"](broker, 0, "EventHub authority")


def main(logs):
    logs.mkdir()
    reference = HERE / "reference.sh"
    subprocess.run([reference, "check"], check=True)
    serial = subprocess.check_output([reference, "serial"], text=True).strip()
    bridge = ["adb", "-s", serial]
    publish_reference(bridge)
    subprocess.run(["sh", ROOT / "tests/fixtures/system-server/build-eventhub-probe.sh"],
                   cwd=ROOT, check=True)
    android(bridge, WORK / "eventhub-probe")
    aether(logs)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("usage: eventhub-native.py NEW_LOG_DIRECTORY")
    main(Path(sys.argv[1]).resolve())
