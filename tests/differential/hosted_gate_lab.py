"""Paired host-only comparisons against the M06 operations, excluding fixture setup."""
import json
import os
from pathlib import Path
import resource
import runpy
import subprocess
import sys
import tempfile
import time

from startup_lab import summary

domain = runpy.run_path(str(Path(__file__).with_name("binder-domain.py")))


def cpu():
    return sum(r.ru_utime + r.ru_stime for r in map(resource.getrusage, (0, -1)))


def sample(mode, paths, child, path):
    initial = cpu()
    start = time.monotonic_ns()
    if mode.startswith("inode"):
        for target in paths:
            if mode == "inode-cli":
                value = subprocess.check_output(["/usr/bin/xattr", "-ps", "aether.android.inode", target]).strip()
            else:
                value = domain["inode_identity"](target)
            if value != b"1000 1000 644 label":
                raise RuntimeError("wrong identity")
    else:
        path.write_bytes(b"")
        child.stdin.write(b"x")
        child.stdin.flush()
        if mode == "ready-poll":
            with path.open() as log:
                while time.monotonic_ns() - start < 2_000_000_000:
                    if any("ready" in line for line in log):
                        break
                    if child.poll() is not None:
                        raise RuntimeError("writer failed")
                    time.sleep(.025)
                else:
                    raise TimeoutError()
        else:
            domain["await_line"](child, path, "ready", 2)
    return dict(mode=mode, wall_ms=(time.monotonic_ns()-start)/1e6, cpu_ms=(cpu()-initial)*1000,
                workers=3 if mode == "inode-cli" else 0, ok=True, load=os.getloadavg())


def measure(root):
    paths = [root / name for name in ("ce", "de", "base.apk")]
    for target in paths:
        target.touch() if target.suffix else target.mkdir()
        subprocess.run(["/usr/bin/xattr", "-w", "aether.android.inode", "1000 1000 644 label", target], check=True)
    path = root / "trace"
    program = """import os,time
os.write(1,b'init')
while os.read(0,1):
    time.sleep(.002)
    os.write(1,b'ready\\n')
"""
    modes = ["inode-cli", "inode-native", "ready-poll", "ready-kqueue"]
    with path.open("ab") as log, subprocess.Popen([sys.executable, "-c", program],
            stdin=subprocess.PIPE, stdout=log) as child:
        try:
            for pair in range(20):
                for mode in modes[::1 if pair % 2 == 0 else -1]:
                    row = dict(sample(mode, paths, child, path), pair=pair)
                    print(json.dumps(row), flush=True)
                    yield row
        finally:
            child.kill()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as directory:
        for result in summary(list(measure(Path(directory)))):
            print(json.dumps(result))
