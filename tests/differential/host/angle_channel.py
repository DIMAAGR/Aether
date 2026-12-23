"""Check that the ANGLE provider refuses malformed streams."""
from contextlib import ExitStack
import os
from pathlib import Path
import re
import socket
import struct
import subprocess

root = Path(__file__).resolve().parents[3]
sdk = Path(os.environ.get("ANDROID_HOME", Path.home() / "Library/Android/sdk"))
wire = (root / "essentials/graphics/gen/ops.h").read_text()
revision = int(re.search(r"0x(\w+)u", wire)[1], 16)
gl = {name: 65 + i for i, name in enumerate(re.findall(r"OP_(gl\w+)", wire))}


def command(op, *words, raw=b""):
    body = struct.pack(f"<{len(words)}I", *words) + raw
    return struct.pack("<II", op, len(body)) + body


def batch(*commands, context=0, draw=0):
    body = b"".join(commands)
    return struct.pack("<IIII", len(body), context, draw, draw) + body


hello = batch(command(1, revision))
context = batch(command(4, 0, 0, 3))
surface = batch(command(5, 0, 8, 8))
current = batch(command(6, 1, 1, 1, 0))
ready = [hello, context, surface, current]
inside = {"context": 1, "draw": 1}
# (name, requests, expected exit)
cases = [
    ("closed before the display", [], 0),
    ("closed after the display", [hello], 0),
    ("wrong revision", [batch(command(1, revision ^ 1))], 7),
    ("request before the revision", [batch(command(2))], 7),
    ("unknown display request", [hello, batch(command(99))], 7),
    ("empty batch", [hello, struct.pack("<IIII", 0, 0, 0, 0)], 7),
    ("batch above the limit", [hello, struct.pack("<IIII", (64 << 20) + 4, 0, 0, 0)], 7),
    ("command past its batch", [hello, batch(struct.pack("<II", 2, 64))], 7),
    ("two replies in a batch", [hello, batch(command(2), command(2))], 7),
    ("context of nobody", [hello, batch(command(gl["glFlush"]), context=1)], 7),
    ("drawing request without a context", [hello, batch(command(gl["glFlush"]))], 7),
    ("share with nobody", [hello, batch(command(4, 0, 5, 3))], 7),
    ("version outside the profile", [hello, batch(command(4, 0, 0, 1))], 7),
    ("short arguments", [*ready, batch(command(gl["glClear"]), **inside)], 7),
    ("long arguments", [*ready, batch(command(gl["glClear"], 0x4000, 0), **inside)], 7),
    ("array smaller than its count", [*ready, batch(command(gl["glUniform4fv"], 0, 100, 4, 0), **inside)], 7),
    ("texture source by address", [*ready, batch(command(gl["glTexImage2D"], 0x0DE1, 0, 0x1908, 1, 1, 0, 0x1908, 0x1401,
                                                         2, 0x1000, 0), **inside)], 7),
    ("reply above the limit", [*ready, batch(command(gl["glGenTextures"], 0x7fffffff), **inside)], 7),
    ("swap larger than the surface", [*ready, batch(command(10, 1, 9, 8), **inside)], 7),
    ("swap of another surface", [*ready, batch(command(10, 2, 8, 8), **inside)], 7),
    ("resize of a missing surface", [*ready, batch(command(9, 3, 8, 8), **inside)], 7),
    ("valid frame", [*ready, batch(command(gl["glClear"], 0x4000), command(10, 1, 8, 8), **inside)], 0),
]
for name, requests, expected in cases:
    with ExitStack() as stack:
        client, service = (stack.enter_context(end) for end in socket.socketpair())
        client.settimeout(45)
        child = subprocess.Popen([root / "essentials/graphics/angle_display", str(service.fileno())],
                                 pass_fds=(service.fileno(),), env={}, stderr=subprocess.DEVNULL,
                                 cwd=sdk / "emulator/lib64/gles_angle")
        stack.callback(child.wait)
        service.close()
        try:
            client.sendall(b"D" if requests else b"")
            for i, request in enumerate(requests):
                client.sendall(request)
                if i + 1 == len(requests) and expected:
                    break
                size = struct.unpack("<I", client.recv(4, socket.MSG_WAITALL))[0]
                reply = b""
                while len(reply) < size:
                    reply += client.recv(size - len(reply))
                if name == "valid frame" and i + 1 == len(requests) and size != 4 + 8 * 8 * 4:
                    raise RuntimeError("unexpected frame size")
            client.shutdown(socket.SHUT_WR)
            code = child.wait(timeout=20)
            if code != expected:
                raise RuntimeError(f"{name}: exit {code}, expected {expected}")
            print(f"ok {name}")
        finally:
            if child.poll() is None:
                child.kill()
