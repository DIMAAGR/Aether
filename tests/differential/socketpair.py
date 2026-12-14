#!/usr/bin/env python3
"""Run one Android ELF over Linux and Aether stream and packet pairs."""
import argparse
import hashlib
from pathlib import Path
import runpy
import subprocess

ROOT = Path(__file__).resolve().parents[2]
HERE = ROOT / "tests/differential"
ART = runpy.run_path(str(HERE / "art-high-heap-bench.py"))
PROBE = ROOT / "target/differential/socketpair/probe"
GUEST = "/data/local/tmp/aether-diff/socketpair-probe"
STREAM = b"socketpair: anonymous stream blocking partial reads reverse peek nonblock eof"
ORACLE = b"socketpair: flags faults bidirectional boundaries peek truncate blocking ready rights half-close hup"


def build():
    PROBE.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(["/bin/sh", "-ec", """
. tests/fixtures/ndk.sh
"$ndk_bin/clang" --target="aarch64-linux-android$API_LEVEL" -O2 -fPIE -pie -Wall -Wextra -Werror \
    -Wl,-z,now,-z,max-page-size=16384,--build-id=sha1 "$1" -o "$2"
""", "build-socketpair", ROOT / "tests/fixtures/socketpair/probe.c", PROBE],
                   cwd=ROOT, check=True)
    return hashlib.sha256(PROBE.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--logs", type=Path, required=True)
    parser.add_argument("--build-only", action="store_true")
    parser.add_argument("--reference-only", action="store_true")
    args = parser.parse_args()
    digest = build()
    print(digest, flush=True)
    if args.build_only:
        return
    args.logs.mkdir(parents=True)
    grant = args.logs.resolve() / "grant"
    grant.write_bytes(b"abc")
    subprocess.run([HERE / "reference.sh", "check"], check=True, timeout=30)
    device = ART["Device"]()
    device.push(PROBE, GUEST)
    device.push(grant, GUEST + ".grant")
    assert device.digests([GUEST]).get(GUEST) == digest
    commands = [("android", [*device.adb, "shell", "-T", GUEST, GUEST + ".grant"])]
    if not args.reference_only:
        commands.append(("aether", [ART["driver"](), "linux-launch", "socketpair", grant]))
    for label, command in commands:
        stdout = args.logs / (label + ".stdout")
        with stdout.open("wb") as out, (args.logs / (label + ".stderr")).open("wb") as err:
            result = subprocess.run(command, cwd=ROOT, stdout=out, stderr=err, timeout=30)
        (args.logs / (label + ".status")).write_text(f"{result.returncode}\n")
        lines = stdout.read_bytes().splitlines()
        assert result.returncode == 0 and ORACLE in lines and STREAM in lines, label
        print(label, STREAM.decode(), flush=True)
        print(label, ORACLE.decode(), flush=True)


if __name__ == "__main__":
    main()
