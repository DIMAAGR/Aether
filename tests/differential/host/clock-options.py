#!/usr/bin/env python3
"""Compare the fixed AET-096 ELF across clock routes on the same host."""

import argparse
import hashlib
import json
from pathlib import Path
import runpy
import statistics
import subprocess

HOST = runpy.run_path(str(Path(__file__).with_name("art-runner-diagnostics.py")))
ROOT = HOST["ROOT"]
OUT = ROOT / "target/differential/clock-options"
MODES = {
    "mediated": "runner-diagnostics",
    "localized": "localized-clock-diagnostics",
    "vdso": "vdso-clock-diagnostics",
}
IDS = (0, 1, 2, 3, 6, 7)


def run(driver, name, args, expected=0):
    result = subprocess.run([driver, "linux-launch", *args], cwd=ROOT, timeout=60,
                            capture_output=True)
    out, err = OUT / f"{name}.stdout", OUT / f"{name}.stderr"
    out.write_bytes(result.stdout)
    err.write_bytes(result.stderr)
    if result.returncode != expected:
        raise RuntimeError(f"{name}: status {result.returncode}, expected {expected}; see {err}")
    if expected == 0 and b"linux: exit_group=0\n" not in result.stderr:
        raise RuntimeError(f"{name}: missing exit_group=0; see {err}")
    return result.stdout.decode().splitlines(), result.stderr


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    if "qemu-system-aarch64" in subprocess.check_output(["ps", "-ax", "-o", "comm="], text=True):
        parser.error("stop Android Emulator before timing")
    OUT.mkdir(parents=True, exist_ok=True)
    subprocess.run(["/bin/sh", "-ec", """
. tests/fixtures/ndk.sh
"$ndk_bin/clang" --target="aarch64-linux-android$API_LEVEL" -O2 -fPIE -pie -ffreestanding \
    -DAETHER_DIAGNOSTIC_CLOCK_CONTRACT -fvisibility=hidden -fno-stack-protector -nostdlib \
    -Wall -Wextra -Werror \
    -Wl,-e,_start,-z,now,-z,max-page-size=16384,--build-id=sha1,--dynamic-linker,/system/bin/linker64 \
    tests/fixtures/process-entry/start.S tests/fixtures/dex-probe/clock_contract.c -lc \
    -o target/differential/clock-options/clock-contract
"""], check=True, cwd=ROOT)
    assert hashlib.sha256((OUT / "clock-contract").read_bytes()).hexdigest() == (
        "a2f58c77b331264ffcba74c33f01182f0f6a689252708ac5c5009f14c8f34de9")
    fixed = ROOT / "target/differential/aet-096/clock-bench"
    assert hashlib.sha256(fixed.read_bytes()).hexdigest() == (
        "3221fabfe6cf5a4ff90fe62ad5da846ae63f139905787bc4f87a10145db948b0")
    drivers = {name: HOST["build"](OUT / "build", feature) for name, feature in MODES.items()}
    for mode, driver in drivers.items():
        for trace in (True, False):
            flags = [] if trace else ["--no-trace"]
            name = f"{mode}-{int(trace)}"
            stdout, err = run(driver, f"{name}-contract", ["art-clock-diagnostic", *flags])
            assert any(line.endswith("canaries=ok advance=ok signal=resumed") for line in stdout)
            assert (b"clock-diag: entrada localizada" in err) == (trace and mode == "localized")
            assert (b"clock-diag: entrada pelo vDSO" in err) == (trace and mode == "vdso")
            assert ("clock_route: diagnostic ELF via AT_SYSINFO_EHDR" in stdout) == (mode == "vdso")
            run(driver, f"{name}-invalid", ["clock-bench", *flags, "invalid"])
            _, err = run(driver, f"{name}-pending", ["clock-bench", *flags, "pending"], expected=3)
            assert b"linux: syscall pendente nr=1023 " in err

    rows = []
    with (OUT / "environment.jsonl").open("w") as conditions, (OUT / "samples.jsonl").open("w") as samples:
        for round_ in range(args.rounds):
            order = list(drivers)
            order = order[round_ % len(order):] + order[:round_ % len(order)]
            for mode in order:
                conditions.write(json.dumps({"round": round_, "mode": mode, **HOST["environment"]()}) + "\n")
                conditions.flush()
                stdout, _ = run(drivers[mode], f"{mode}-{round_}-bench", ["clock-bench", "--no-trace"])
                values = {key: [] for key in IDS}
                for line in stdout:
                    if "\t" not in line:
                        continue
                    clock, sample, count, control, measured = map(int, line.split("\t"))
                    assert len(values[clock]) == sample and count == 200_000 and measured > control > 0
                    values[clock].append((measured - control) / count)
                assert all(len(group) == 7 for group in values.values())
                row = {"round": round_, "mode": mode, "ns_per_call": values}
                rows.append(row)
                samples.write(json.dumps(row) + "\n")
                samples.flush()
    with (OUT / "summary.tsv").open("w") as summary:
        print("mode\tclockid\tn\tmedian_ns\tmin_ns\tmax_ns", file=summary)
        for mode in MODES:
            for key in IDS:
                group = [value for row in rows if row["mode"] == mode for value in row["ns_per_call"][key]]
                print(f"{mode}\t{key}\t{len(group)}\t{statistics.median(group):.2f}\t"
                      f"{min(group):.2f}\t{max(group):.2f}", file=summary)


if __name__ == "__main__":
    main()
