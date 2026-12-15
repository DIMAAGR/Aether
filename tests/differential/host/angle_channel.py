"""Check the private host protocol independently from the Android driver."""
from contextlib import ExitStack
import os
from pathlib import Path
import socket
import subprocess

root = Path(__file__).resolve().parents[3]
sdk = Path(os.environ.get("ANDROID_HOME", Path.home() / "Library/Android/sdk"))
for payload, expected in [(b"", 0), (b"D", 0), (b"?", 7), (b"DD", 0), (b"DP", 7), (b"DIa", 7), (b"DI04apMVFGUSX", 0)]:
    with ExitStack() as stack:
        client, service = (stack.enter_context(end) for end in socket.socketpair())
        client.settimeout(45)
        child = subprocess.Popen([root / "target/m05-egl/angle_display", str(service.fileno())],
                                 pass_fds=(service.fileno(),), env={}, cwd=sdk / "emulator/lib64/gles_angle")
        service.close()
        try:
            for request in payload:
                client.sendall(bytes([request]))
                if payload == b"D":
                    break  # Withdraw before reading the display reply.
                if request == ord("4"):
                    fields = client.recv(36, socket.MSG_WAITALL)
                    if len(fields) != 36 or int.from_bytes(fields[4:8], "little") < 8:
                        raise RuntimeError("invalid component sizes")
                if request == ord("M"):
                    info = client.recv(1024, socket.MSG_WAITALL)
                    caps = client.recv(176, socket.MSG_WAITALL)
                    if len(caps) != 176 or int.from_bytes(caps[12:16], "little") < 64:
                        raise RuntimeError("invalid capabilities")
                    if len(info) != 1024 or b"Metal" not in info[256:512] or b"OpenGL ES 2." not in info[512:768]:
                        raise RuntimeError("unexpected context")
                reply = client.recv(1)
                if reply != (bytes([request]) if expected == 0 or request in b"DI" else b""):
                    raise RuntimeError("unexpected display response")
            client.close()
            if child.wait(timeout=10) != expected:
                raise RuntimeError("unexpected display exit")
            print(f"requests={len(payload)} exit={child.returncode}")
        finally:
            if child.poll() is None:
                child.kill()
                child.wait()
