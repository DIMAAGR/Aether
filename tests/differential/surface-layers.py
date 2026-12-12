#!/usr/bin/env python3
"""Compare logical container creation and lifetime with SurfaceFlinger."""
import argparse
import hashlib
from pathlib import Path
import re
import runpy
import subprocess
import sys
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BINDER = runpy.run_path(str(HERE / "binder-domain.py"))
PROBE = ROOT / "target/differential/aet-029/uapi/surface-probe"
GUEST = "/data/local/tmp/aether-scene-probe"
PARENT = "AetherSceneProbeParent"
CHILD = "AetherSceneProbeChild"
READY = "surface-layers: created parent and child; geometry transaction accepted"


def android(logs):
    logs.mkdir()
    reference = HERE / "reference.sh"
    subprocess.run([reference, "check"], check=True)
    serial = subprocess.check_output([reference, "serial"], text=True).strip()
    adb = ["adb", "-s", serial]
    subprocess.run([*adb, "push", PROBE, GUEST], check=True)
    digest = hashlib.sha256(PROBE.read_bytes()).hexdigest()
    assert subprocess.check_output([*adb, "shell", "sha256sum", GUEST],
                                   text=True).split()[0] == digest
    with (logs / "surface.stdout").open("wb") as out, (logs / "surface.stderr").open("wb") as err:
        with subprocess.Popen([*adb, "shell", "-T", "su", "0", GUEST, "surface-layers"],
                              stdin=subprocess.PIPE, stdout=out, stderr=err) as probe:
            try:
                BINDER["await_line"](probe, logs / "surface.stdout", READY)
                # A native Binder transaction is queued before the reference SF
                # commits the snapshot. The dumps are sampled until it catches up.
                def dump():
                    return subprocess.check_output([*adb, "shell", "dumpsys", "SurfaceFlinger", "--list"],
                                                   text=True, timeout=10)
                end = time.monotonic() + 5
                while time.monotonic() < end:
                    names = dump()
                    if all(name in names for name in (PARENT, CHILD)):
                        break
                    time.sleep(0.05)
                else:
                    raise RuntimeError("reference scene never contained both layers")
                (logs / "live.txt").write_text(names)
                with (logs / "frontend.txt").open("wb") as trace:
                    subprocess.run([*adb, "shell", "dumpsys", "SurfaceFlinger", "--frontend"],
                                   stdout=trace, check=True, timeout=10)
                frontend = (logs / "frontend.txt").read_text()
                assert re.search(rf"├─ {PARENT}#\d+\s+│  └─ {CHILD}#\d+", frontend)
                assert re.search(rf"{CHILD}#\d+\s+invisible reason=hidden by parent or layer flag\s+"
                                 r"bounds=\{12,21,111,112\}", frontend)

                probe.stdin.write(b"x")
                probe.stdin.flush()
                status = probe.wait(timeout=10)
                (logs / "surface.status").write_text(f"{status}\n")
                assert status == 0
                end = time.monotonic() + 5
                while time.monotonic() < end:
                    names = dump()
                    if not any(name in names for name in (PARENT, CHILD)):
                        break
                    time.sleep(0.05)
                else:
                    raise RuntimeError("reference scene retained layers after all references closed")
                (logs / "released.txt").write_text(names)
            finally:
                if probe.poll() is None:
                    probe.kill()
    return (logs / "surface.stdout").read_text().splitlines()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("property_areas", type=Path)
    parser.add_argument("--logs", type=Path, required=True)
    args = parser.parse_args()
    args.logs.mkdir(parents=True)
    subprocess.run(["sh", ROOT / "tests/fixtures/binder-uapi/build.sh", "--surface"], check=True)
    observed = android(args.logs / "android")
    subprocess.run([sys.executable, HERE / "binder-domain.py", "--surface-layers",
                    args.property_areas, "--logs", args.logs / "aether"], check=True)
    actual = [line for line in (args.logs / "aether/release/surface.stdout").read_text().splitlines()
              if line.startswith(("surface-probe:", "surface-layers:"))]
    assert observed == actual and READY in actual
    print("surface-layers: reference and Aether agree on the Binder lifecycle")


if __name__ == "__main__":
    main()
