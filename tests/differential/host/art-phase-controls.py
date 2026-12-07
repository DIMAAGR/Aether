#!/usr/bin/env python3
"""Run interpreted ART workload controls without modifying the historical DEX."""

import hashlib
import json
import os
from pathlib import Path
import runpy
import statistics
import subprocess
import tempfile

HOST = runpy.run_path(str(Path(__file__).with_name("art-runner-diagnostics.py")))
ROOT = HOST["ROOT"]
OUT = ROOT / "target/differential/art/phase-controls"
EXPECTED = {"strings": -2126187184, "allocation": -49904, "synchronized": -2072239280}


def main():
    if "qemu-system-aarch64" in subprocess.check_output(["ps", "-ax", "-o", "comm="], text=True):
        raise SystemExit("stop Android Emulator before timing")
    OUT.mkdir(parents=True, exist_ok=True)
    source = ROOT / "tests/fixtures/dex-probe/art_high_heap/ArtPhaseControls.java"
    sdk = Path(os.environ.get("ANDROID_HOME", Path.home() / "Library/Android/sdk"))
    with tempfile.TemporaryDirectory() as work:
        subprocess.run(["javac", "--release", "11", "-d", work, source], check=True)
        subprocess.run([sdk / "build-tools/36.1.0/d8", "--debug", "--min-api", "35", "--output",
                        OUT, *sorted(Path(work).glob("*.class"))], check=True)
    print("DEX SHA-256:", hashlib.sha256((OUT / "classes.dex").read_bytes()).hexdigest(), flush=True)
    driver = HOST["build"](OUT / "build", "runner-diagnostics")
    differences = {phase: [] for phase in EXPECTED}
    with (OUT / "environment.jsonl").open("w") as environment:
        for sample in range(6):
            args = ["reverse"] if sample % 2 else []
            environment.write(json.dumps({"sample": sample, **HOST["environment"]()}) + "\n")
            environment.flush()
            result = subprocess.run([driver, "linux-launch", "dex-high-heap", "--no-trace",
                                     "art-controls", *args], cwd=ROOT, capture_output=True, timeout=90)
            (OUT / f"{sample}.stdout").write_bytes(result.stdout)
            (OUT / f"{sample}.stderr").write_bytes(result.stderr)
            result.check_returncode()
            assert b"linux: exit_group=0\n" in result.stderr
            assert "gc_total" in HOST["BENCH"]["gc_metrics"](result.stderr.decode().splitlines())
            counts = dict.fromkeys(EXPECTED, 0)
            for line in result.stdout.decode().splitlines():
                if not line.startswith("control "):
                    continue
                _, phase, *values = line.split()
                round_, count, checksum, original, control = map(int, values)
                assert count == 100_000 and round_ == counts[phase] and checksum == EXPECTED[phase]
                assert original > 0 and control > 0
                differences[phase].append((original, control))
                counts[phase] += 1
            assert set(counts.values()) == {7}
    print("phase\tn\toriginal_ms\tcontrol_ms\tpaired_delta_ms\tmin_delta_ms\tmax_delta_ms")
    for phase, pairs in differences.items():
        original, control = zip(*pairs, strict=True)
        deltas = [(a - b) / 1e6 for a, b in pairs]
        print(f"{phase}\t{len(pairs)}\t{statistics.median(original) / 1e6:.3f}\t"
              f"{statistics.median(control) / 1e6:.3f}\t{statistics.median(deltas):.3f}\t"
              f"{min(deltas):.3f}\t{max(deltas):.3f}")


if __name__ == "__main__":
    main()
