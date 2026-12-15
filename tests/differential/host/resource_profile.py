"""AET-038. Native profile control on disposable resources on this Mac."""
import fcntl
import os
from pathlib import Path
import plistlib
import socket
import subprocess
import tempfile
from runner_profile import SANDBOX, bundle


def exercise(root):
    probe = root / "probe"
    subprocess.run(["xcrun", "clang", "-Wall", "-Wextra", "-Werror",
                    Path(__file__).with_name("resource_probe.c"), "-o", probe], check=True)
    outside, second = root / "fixture", root / "second"
    outside.write_bytes(b"A")
    second.write_bytes(b"A")
    indirect = root / "link"
    indirect.symlink_to(outside)
    policy = root / "fixture.plist"
    policy.write_bytes(plistlib.dumps({SANDBOX: True}))
    worker, inside, _ = bundle(root, "files", probe, outside, second, policy, hardened=False)
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        listener.listen(1)
        listener.settimeout(2)
        for executable, sandbox in [(probe, 0), (worker, 1)]:
            reader, writer = os.pipe()
            with os.fdopen(reader, "rb") as source, os.fdopen(writer, "wb", buffering=0) as sink:
                excluded = fcntl.fcntl(reader, fcntl.F_DUPFD_CLOEXEC, 120)
                try:
                    sink.write(b"P")
                    subprocess.run([executable, inside, outside, indirect,
                                    str(listener.getsockname()[1]), str(source.fileno()),
                                    str(excluded), str(sandbox)], pass_fds=(reader,), timeout=10, check=True)
                finally:
                    os.close(excluded)
            if not sandbox:
                peer, _ = listener.accept()
                peer.close()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="aether-files-", dir="/private/tmp") as directory:
        exercise(Path(directory))
