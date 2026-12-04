#!/usr/bin/env python3
"""Mede os dois perfis TLS no bootstrap real, sem debugger e sem trace de syscalls."""

import json
import os
from pathlib import Path
import re
from statistics import median
import subprocess
import sys

root = Path(__file__).resolve().parents[3]
rows = subprocess.check_output(
    ["cargo", "test", "--release", "--locked", "--test", "differential",
     "--no-run", "--message-format=json"], cwd=root, text=True
)
driver = next(
    row["executable"]
    for row in map(json.loads, rows.splitlines())
    if row.get("executable") and row["target"]["name"] == "differential"
)
n = int(sys.argv[1]) if len(sys.argv) == 2 else 11
if n < 2:
    sys.exit("indique pelo menos duas rodadas")

print("rodada\testrategia\tcarga_ns\texecucao_ns")
measurements = {"tlv": [], "bridge": []}
for i in range(n):
    variants = ["tlv", "bridge"] if i % 2 == 0 else ["bridge", "tlv"]
    for strategy in variants:
        result = subprocess.run(
            [driver, "linux-worker", "tests/fixtures/process-entry/build/bionic-entry",
             "1", "AETHER_PROBE=5"],
            cwd=root, capture_output=True, text=True, timeout=15,
            env={**os.environ, "AETHER_BIONIC_TLS": strategy, "AETHER_BIONIC_NO_TRACE": "1"},
            check=False
        )
        if result.returncode != 40 or "linux: exit_group=40" not in result.stderr:
            raise RuntimeError(result.stdout + result.stderr)
        load = int(re.search(r"carga do intérprete ns (\d+)", result.stdout)[1])
        run = int(re.search(r"execução do bootstrap ns (\d+)", result.stderr)[1])
        if i:
            measurements[strategy].append((load, run))
        print(f"{i}\t{strategy}\t{load}\t{run}")
for strategy, samples in measurements.items():
    load, run = map(median, zip(*samples))
    print(f"# {strategy} mediana_carga_ns={load:.0f} mediana_execucao_ns={run:.0f}")
