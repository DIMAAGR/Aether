#!/usr/bin/env python3
"""Exercise the Linux socket ABI over one host-admitted connection."""

import argparse
import array
import hashlib
import os
from pathlib import Path
import runpy
import socket
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
HERE = ROOT / "tests/differential"
GUEST = "/data/local/tmp/aether-diff/unix-stream-probe"
PROBE = ROOT / "target/differential/aet-029/unix-stream-probe"
ORACLE = b"unix-stream: data=matched peek=preserved faults=matched close=eof+epipe timeout=ok cancel=hup rights=shared-offset"
DENIED = b"unix-stream: ungranted-right=truncated"
SHUTDOWN = b"unix-stream: shutdown=unconnected-state+write-half-close"
ART = runpy.run_path(str(HERE / "art-high-heap-bench.py"))


def build():
    PROBE.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(["/bin/sh", "-ec", """
. tests/fixtures/ndk.sh
"$ndk_bin/clang" --target="aarch64-linux-android$API_LEVEL" -O2 -fPIE -pie -Wall -Wextra -Werror \
    -Wl,-z,now,-z,max-page-size=16384,--build-id=sha1 "$1" -o "$2"
""", "build-unix-stream-probe", ROOT / "tests/fixtures/unix-stream/probe.c", PROBE],
                   cwd=ROOT, check=True)
    return hashlib.sha256(PROBE.read_bytes()).hexdigest()


def reference(logs, digest):
    subprocess.run([HERE / "reference.sh", "check"], check=True, timeout=30)
    device = ART["Device"]()
    device.push(PROBE, GUEST)
    assert device.digests([GUEST]).get(GUEST) == digest
    stdout = logs / "android.stdout"
    with stdout.open("wb") as out, (logs / "android.stderr").open("wb") as err:
        result = subprocess.run([*device.adb, "shell", "-T",
                                 f"chmod 755 {GUEST} && timeout -k 2 15 {GUEST} reference"],
                                stdout=out, stderr=err, timeout=20)
    (logs / "android.status").write_text(f"{result.returncode}\n")
    lines = stdout.read_bytes().splitlines()
    assert result.returncode == 0 and ORACLE in lines and SHUTDOWN in lines
    print("Android 16 KiB: matched", flush=True)


def aether(logs, digest):
    driver = ART["driver"]()
    stdout = logs / "aether.stdout"
    stderr = logs / "aether.stderr"
    with tempfile.TemporaryDirectory(prefix="aet-") as temporary, \
            socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as listener, \
            stdout.open("wb") as out, stderr.open("wb") as err:
        endpoint = str(Path(temporary) / "socket")
        grant = Path(temporary) / "grant"
        other = Path(temporary) / "ungranted"
        grant.write_bytes(b"abc")
        other.write_bytes(b"xyz")
        listener.bind(endpoint)
        listener.listen(1)
        listener.settimeout(10)
        with subprocess.Popen([driver, "linux-launch", "unix-stream", endpoint, grant],
                              cwd=ROOT, stdout=out, stderr=err) as worker:
            try:
                connection, _ = listener.accept()
                with connection:
                    connection.settimeout(5)
                    # SOL_LOCAL, LOCAL_PEERPID from the Darwin SDK sys/un.h.
                    assert connection.getsockopt(0, 2) == worker.pid
                    request = bytearray()
                    while len(request) < 7:
                        chunk = connection.recv(7 - len(request))
                        assert chunk, "worker closed the connection before a complete request"
                        request.extend(chunk)
                    assert request == b"request"
                    connection.sendall(b"response")
                    with grant.open("rb", buffering=0) as resource:
                        resource.seek(1)
                        assert connection.sendmsg([b"f"], [(socket.SOL_SOCKET, socket.SCM_RIGHTS,
                                                              array.array("i", [resource.fileno()]))]) == 1
                        byte, controls, flags, _ = connection.recvmsg(1, socket.CMSG_SPACE(array.array("i").itemsize))
                        returned = []
                        try:
                            for level, kind, data in controls:
                                if (level, kind) == (socket.SOL_SOCKET, socket.SCM_RIGHTS):
                                    returned.extend(array.array("i", data))
                            assert byte == b"r" and len(returned) == 1 and not (flags & socket.MSG_CTRUNC)
                            assert os.read(returned[0], 1) == b"c" and resource.tell() == 3
                        finally:
                            for fd in returned:
                                os.close(fd)
                    with other.open("rb") as resource:
                        assert connection.sendmsg([b"x"], [(socket.SOL_SOCKET, socket.SCM_RIGHTS,
                                                              array.array("i", [resource.fileno()]))]) == 1
                    assert connection.recv(1) == b""
                    connection.sendall(b"z")
                status = worker.wait(timeout=8)
            finally:
                if worker.poll() is None:
                    worker.kill()
                (logs / "aether.status").write_text(f"{worker.wait()}\n")
    lines = stdout.read_bytes().splitlines()
    assert status == 0 and ORACLE in lines and DENIED in lines and SHUTDOWN in lines
    assert f"sha256: {digest}".encode() in stdout.read_bytes().splitlines()
    assert b"linux: exit_group=0\n" in stderr.read_bytes()
    print("Aether: matched; native peer PID checked", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--logs", required=True, type=Path)
    parser.add_argument("--host-only", action="store_true")
    args = parser.parse_args()
    logs = args.logs.resolve()
    logs.mkdir(parents=True, exist_ok=False)
    digest = build()
    print(f"{digest} unix-stream-probe", flush=True)
    if not args.host_only:
        reference(logs, digest)
    aether(logs, digest)


if __name__ == "__main__":
    main()
