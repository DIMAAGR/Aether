#!/bin/sh
# AET-042. Both formats are built from the same ARM64 assembly source.
set -eu
cd "$(dirname "$0")/../../.."
root=$(pwd)
. tests/fixtures/ndk.sh
fixture="$root/tests/fixtures/arm64-bench"
out="$root/target/bench/arm64"
mkdir -p "$out"
build_elf "$fixture" 16384 payload.S libarm64_bench.so
xcrun clang -arch arm64 -dynamiclib -Wl,-install_name,libarm64_bench.dylib \
    "$fixture/payload.S" -o "$fixture/build/libarm64_bench.dylib"
cargo test --locked --release --test differential --no-run --message-format=json > "$out/driver.jsonl"
driver=$(python3 -c 'import json,sys
print(next(r["executable"] for r in map(json.loads, sys.stdin)
           if r.get("executable") and r["target"]["name"] == "differential"))' < "$out/driver.jsonl")

snapshot() {
    {
        date -u '+%Y-%m-%dT%H:%M:%SZ'
        memory_pressure -Q
        sysctl vm.swapusage vm.loadavg
        vm_stat
        pmset -g therm
        pmset -g batt | sed -n '1p'
        printf '\nCPU %%  PROCESS\n'
        ps -A -r -o '%cpu=,ucomm=' | head -12
        printf '\nAndroid Emulator processes\n'
        ps -A -o comm= | awk -F/ '
            $NF ~ /^(emulator|qemu-system-aarch64(-headless)?)$/ { print $NF; found = 1 }
            END { if (!found) print "none" }
        '
    } > "$1"
}

snapshot "$out/ambiente-antes.txt"
"$driver" arm64-bench > "$out/output.txt"
snapshot "$out/ambiente-depois.txt"

python3 - "$out" "$fixture/build" <<'PY'
import hashlib
import json
from math import ceil
from pathlib import Path
from statistics import median
import subprocess
import sys

out, fixture = map(Path, sys.argv[1:])

def command(*args):
    return subprocess.check_output(args, text=True).strip()

def stats(values):
    values = sorted(values)
    return {"p05": values[ceil(0.05 * len(values)) - 1], "p50": median(values),
            "p95": values[ceil(0.95 * len(values)) - 1]}

code = {}
samples = {"entrada": [], "corpo": []}
for line in (out / "output.txt").read_text().splitlines():
    kind, *fields = line.split("\t")
    if kind == "codigo":
        scenario, size, digest = fields
        code[scenario] = {"bytes": int(size), "sha256": digest}
    if kind == "amostra":
        scenario, round_id, calls, iterations, native_ns, elf_ns, checksum = fields
        values = map(int, (round_id, calls, iterations, native_ns, elf_ns))
        samples[scenario].append(dict(zip(("rodada", "chamadas", "iteracoes_por_chamada",
                                           "macho_ns", "elf_ns"), values), checksum=checksum))

assert code.keys() == samples.keys()
for rows in samples.values():
    assert [row["rodada"] for row in rows] == list(range(40))
    assert len({(r["chamadas"], r["iteracoes_por_chamada"]) for r in rows}) == 1

def per_operation(scenario, elapsed):
    return stats(r[elapsed] / (r["chamadas"] * r["iteracoes_por_chamada"]) for r in samples[scenario])

ratio = stats(100 * row["macho_ns"] / row["elf_ns"] for row in samples["corpo"])
report = {
    "host": {
        "macos": command("sw_vers", "-productVersion"), "build": command("sw_vers", "-buildVersion"),
        "modelo": command("sysctl", "-n", "hw.model"), "cpu": command("sysctl", "-n", "machdep.cpu.brand_string"),
        "nucleos_performance": int(command("sysctl", "-n", "hw.perflevel0.physicalcpu")),
        "nucleos_efficiency": int(command("sysctl", "-n", "hw.perflevel1.physicalcpu")),
        "memoria_bytes": int(command("sysctl", "-n", "hw.memsize")),
        "energia": command("pmset", "-g", "batt").splitlines()[0], "termica": command("pmset", "-g", "therm"),
        "modo": "release", "rustc": command("rustc", "--version"), "clang_macho": command("xcrun", "clang", "--version").splitlines()[0],
        "ndk": "r28c (28.2.13676358)",
    },
    "arquivos": {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(fixture.glob("libarm64_bench.*"))},
    "ambiente": {moment: (out / f"ambiente-{moment}.txt").read_text() for moment in ("antes", "depois")},
    "codigo_em_memoria": code,
    "resumo": {
        scenario: {"macho": per_operation(scenario, "macho_ns"), "elf": per_operation(scenario, "elf_ns")}
        for scenario in samples
    },
    "vazao_elf_sobre_macho_percentual": ratio,
    "meta_percentual": 95,
    "amostras": samples,
}
(out / "resultado.json").write_text(json.dumps(report, indent=2) + "\n")
print(json.dumps({"resumo": report["resumo"], "vazao_elf_sobre_macho_percentual": ratio}, indent=2))
print(f"Relatório: {out / 'resultado.json'}")
PY
