#!/usr/bin/env python3
"""Interleave uninstrumented and diagnostic Aether workers on macOS."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import runpy
import statistics
import subprocess
import time

ROOT = Path(__file__).resolve().parents[3]
BENCH = runpy.run_path(str(ROOT / "tests/differential/art-high-heap-bench.py"))
ART = ROOT / "target/differential/art"
CASES = ("references", "barriers", "memory", "throughput")


def build(target, feature):
    command = ["cargo", "test", "--locked", "--release", "--no-default-features",
               "--test", "differential", "--no-run", "--message-format=json"]
    if feature:
        command.extend(("--features", feature))
    output = subprocess.check_output(command, cwd=ROOT, text=True,
                                     env=dict(os.environ, CARGO_TARGET_DIR=str(target)))
    return next(row["executable"] for row in map(json.loads, output.splitlines())
                if row.get("executable") and row["target"]["name"] == "differential")


def measure(executable, case, raw):
    start = time.clock_gettime_ns(time.CLOCK_MONOTONIC)
    result = subprocess.run([executable, "linux-launch", "dex-high-heap", "--no-trace", case],
                            cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=90)
    end = time.clock_gettime_ns(time.CLOCK_MONOTONIC)
    raw.with_suffix(".stdout").write_bytes(result.stdout)
    raw.with_suffix(".stderr").write_bytes(result.stderr)
    result.check_returncode()
    stdout, stderr = [stream.decode().splitlines() for stream in (result.stdout, result.stderr)]
    assert "linux: exit_group=0" in stderr and not any(s.startswith("linux: nr=") for s in stderr)
    sample = {"wall_ms": (end - start) / 1e6, **BENCH["gc_metrics"](stderr)}
    assert "gc_total" in sample
    sample["guest_ms"], = [int(s.split()[-1]) / 1e6 for s in stderr
                            if s.startswith("medição: execução do bootstrap ns ")]
    if case == "memory":
        sample.update(BENCH["memory"](stdout))
    elif case == "throughput":
        sample.update(BENCH["throughput"](stdout, []))
    else:
        expected = (ART / "reference" / f"{case}.stdout").read_text().splitlines()
        assert [line for line in stdout if line.startswith("heap ")] == expected
    markers = {}
    counters = {}
    snapshots = {}
    memory = {}
    for line in stderr:
        if line.startswith("runner-diag phase "):
            _, _, name, stamp = line.split()
            markers[name] = int(stamp)
        elif line.startswith("runner-diag syscall "):
            _, _, nr, count, samples, elapsed = line.split()
            counters[nr] = dict(calls=int(count), samples=int(samples), elapsed_ns=int(elapsed))
        elif line.startswith("mach-diag "):
            _, nr, operation, *values = line.split()
            memory.setdefault(nr, {})[operation] = dict(zip(
                ("calls", "bytes", "max", "up_to_16", "up_to_256", "up_to_16k", "over_16k",
                 "samples", "elapsed_ns"), map(int, values), strict=True))
        elif line.startswith("runner-diag sample "):
            _, _, phase, round_, *counts = line.split()
            snapshots.setdefault(phase, {})[int(round_)] = list(map(int, counts))
    if markers:
        launch, exit_group = markers["bootstrap"], markers["exit_group"]
        assert start <= launch < exit_group <= end
        sample["host_preparation_ms"] = (launch - start) / 1e6
        sample["host_reap_ms"] = (end - exit_group) / 1e6
        if case == "throughput":
            (initial, main), = [tuple(map(int, s.split()[1:])) for s in stdout
                                if s.startswith("throughput-main ")]
            final, = [int(s.split()[1]) for s in stdout if s.startswith("throughput-end ")]
            assert launch <= initial <= main < final <= exit_group
            sample["guest_initialization_ms"] = (initial - launch) / 1e6
            sample["guest_shutdown_ms"] = (exit_group - final) / 1e6
        sample["syscalls"] = counters
        if memory:
            sample["mach"] = memory
        if snapshots:
            ids = (63, 98, 113, 215, 222, 226, 233)
            assert case == "throughput" and snapshots.keys() == sample["fases"].keys()
            for snapshots_by_round in snapshots.values():
                assert set(snapshots_by_round) == set(range(7))
            sample["phase_syscalls"] = {
                phase: dict(zip(ids, (b - a for a, b in zip(rounds[0], rounds[6], strict=True)), strict=True))
                for phase, rounds in snapshots.items()
            }
    return sample


def summarize_mach(rows, output):
    grouped = {}
    for row in rows:
        for syscall, operations in row.get("mach", {}).items():
            for op, data in operations.items():
                key = (row["case"], row["flavor"], int(syscall), op)
                group = grouped.setdefault(key, [])
                group.append({**data, "projected_ms":
                              data["calls"] * data["elapsed_ns"] / data["samples"] / 1e6})
    if not grouped:
        return
    with output.open("w") as summary:
        metrics = ("calls", "bytes", "max", "up_to_16", "up_to_256", "up_to_16k",
                   "over_16k", "samples", "projected_ms")
        header = ["case", "flavor", "syscall", "op", "workers", *metrics, "min_ms", "max_ms"]
        print(*header, sep="\t", file=summary)
        for key, group in sorted(grouped.items()):
            values = [f"{statistics.median(d[m] for d in group):.6g}" for m in metrics]
            costs = [d["projected_ms"] for d in group]
            print(*key, len(group), *values, f"{min(costs):.6g}", f"{max(costs):.6g}",
                  sep="\t", file=summary)


def environment():
    commands = {
        "vm": ["/usr/bin/vm_stat"],
        "swap": ["/usr/sbin/sysctl", "vm.swapusage", "hw.memsize"],
        "pressure": ["/usr/bin/memory_pressure", "-Q"],
        "battery": ["/usr/bin/pmset", "-g", "batt"],
        "thermal": ["/usr/bin/pmset", "-g", "therm"],
        "load": ["/usr/sbin/sysctl", "-n", "vm.loadavg"],
        "processes": ["/bin/ps", "-arxww", "-o", "pid,%cpu,rss,comm"],
    }
    report = {"utc_ns": time.time_ns()}
    for name, args in commands.items():
        run = subprocess.run(args, text=True, capture_output=True, timeout=10)
        lines = run.stdout.splitlines()
        report[name] = {"status": run.returncode, "stdout": lines[:13] if name == "processes" else lines,
                        "stderr": run.stderr.splitlines()}
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rounds", type=int, default=10)
    parser.add_argument("--case", action="append", choices=CASES)
    features = parser.add_mutually_exclusive_group()
    features.add_argument("--guest-memory", action="store_true")
    features.add_argument("--clock-routes", action="store_true")
    features.add_argument("--coalesced-memory", action="store_true")
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    if subprocess.check_output(["ps", "-ax", "-o", "comm="], text=True).find("qemu-system-aarch64") >= 0:
        parser.error("encerre o emulador antes das medições")
    if args.rounds < 1:
        parser.error("--rounds precisa ser positivo")
    cases = args.case or CASES
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    raw = output / "raw"
    raw.mkdir(exist_ok=True)
    memory = args.guest_memory or args.coalesced_memory
    if memory:
        feature = "guest-memory-diagnostics"
    else:
        feature = "runner-diagnostics"
    flavors = {"baseline": None, "diagnostic": feature}
    if args.coalesced_memory:
        flavors["coalesced"] = "coalesced-guest-memory-diagnostics"
    if args.clock_routes:
        flavors.update(localized="localized-clock-diagnostics", vdso="vdso-clock-diagnostics")
    binaries = {flavor: build(output / f"build-{flavor}", features)
                for flavor, features in flavors.items()}
    checks = None
    rows = []
    with ((output / "samples.jsonl").open("w") as samples,
          (output / "environment.jsonl").open("w") as conditions):
        for round_ in range(args.rounds):
            conditions.write(json.dumps({"round": round_, "stage": "before", **environment()}) + "\n")
            conditions.flush()
            for case in cases:
                order = tuple(binaries)
                offset = round_ % len(order)
                order = order[offset:] + order[:offset]
                if round_ // len(order) % 2:
                    order = order[::-1]
                for flavor in order:
                    data = measure(binaries[flavor], case, raw / f"{case}-{round_}-{flavor}")
                    if case == "throughput":
                        current = {key: phase[0]["checksum"] for key, phase in data["fases"].items()}
                        if checks is None:
                            checks = current
                        assert checks == current
                    assert bool(data.get("syscalls")) == (flavor != "baseline")
                    assert bool(data.get("mach")) == (memory and flavor != "baseline")
                    row = {"round": round_, "case": case, "flavor": flavor, **data}
                    rows.append(row)
                    samples.write(json.dumps(row) + "\n")
                    samples.flush()
            conditions.write(json.dumps({"round": round_, "stage": "after", **environment()}) + "\n")
            conditions.flush()
            print(f"{round_ + 1}/{args.rounds}", flush=True)
    with (output / "summary.tsv").open("w") as summary:
        summary.write("case\tflavor\tmetric\tn\tmedian\tmin\tmax\n")
        for case in cases:
            for flavor in binaries:
                group = [row for row in rows if row["case"] == case and row["flavor"] == flavor]
                metrics = {key for row in group for key, value in row.items()
                           if isinstance(value, (int, float)) and key != "round"}
                for key in sorted(metrics):
                    values = [row[key] for row in group if key in row]
                    summary.write(f"{case}\t{flavor}\t{key}\t{len(values)}\t"
                                  f"{statistics.median(values)}\t{min(values)}\t{max(values)}\n")
    summarize_mach(rows, output / "mach-summary.tsv")
    hashes = {name: hashlib.sha256(Path(binary).read_bytes()).hexdigest()
              for name, binary in binaries.items()}
    print(json.dumps({"checksums": checks, "drivers_sha256": hashes}, sort_keys=True))


if __name__ == "__main__":
    main()
