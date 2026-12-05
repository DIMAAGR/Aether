#!/bin/sh
# Executa a prova Mach-O nativa e valida a cobertura da baseline de heap alto.
set -eu
cd "$(dirname "$0")/../.."

src=tests/fixtures/dex-probe
out=target/differential/art/high-heap
mkdir -p "$out"
test "$(uname -sm)" = 'Darwin arm64'
sip=$(csrutil status)
test "$sip" = 'System Integrity Protection status: enabled.'
xcrun clang -arch arm64 -march=armv8.2-a+lse -O3 -Wall -Wextra -Werror \
    "$src/heap_arena.c" "$src/heap_cases.c" "$src/heap_address.S" -o "$out/heap-arena"
codesign --verify --strict "$out/heap-arena"
test -z "$(codesign -d --entitlements - "$out/heap-arena" 2>/dev/null)"
{
    sw_vers
    printf '%s\n' "$sip"
    sysctl hw.model hw.ncpu hw.memsize machdep.cpu.brand_string
    xcrun clang --version
    printf 'sdk\t%s\n' "$(xcrun --show-sdk-version)"
    xcrun size -m "$out/heap-arena" | sed 's/[[:blank:]]*$//'
    shasum -a 256 "$src"/heap_arena.c "$src"/heap_arena.h "$src"/heap_cases.c "$src"/heap_address.S
    for profile in full alternate; do
        "$out/heap-arena" "$profile"
        printf 'process-exit\t%s\t0\n' "$profile"
    done
} > "$out/macos.tsv"
python3 - "$out" <<'PY'
from collections import defaultdict
from pathlib import Path
from statistics import median, quantiles
import sys

output = Path(sys.argv[1])
lines = (output / "macos.tsv").read_text().splitlines()
samples = defaultdict(dict)
memory = {}
faults = {}
released = set()
for line in lines:
    fields = line.split("\t")
    if fields[0] == "sample":
        base, size, workers, mode, strategy, attempt, ns = fields[1:]
        key = (int(base), int(size), int(workers), mode, strategy)
        assert int(attempt) not in samples[key] and float(ns) > 0, key
        samples[key][int(attempt)] = float(ns)
    elif fields[0] == "memory":
        phase, *values = fields[1:]
        workers, scope, *metrics = map(int, values)
        memory[phase, workers, scope] = metrics
    elif fields[0] == "fault":
        faults[fields[1]] = fields[2]
    elif fields[0] == "released" and fields[2] == "OK":
        released.add(int(fields[1]))

assert len(released) == 3 and 448 in released
assert {line for line in lines if line.startswith("process-exit\t")} == {
    f"process-exit\t{profile}\t0" for profile in ("full", "alternate")
}
assert set(faults) == {"guard-read", "guard-write", "readonly-write", "nx-execute"}
assert set(faults.values()) <= {"SIGBUS", "SIGSEGV"}
if any(row.split()[-1:] == ["26A428"] for row in lines if row.startswith("BuildVersion:")):
    assert set(faults.values()) == {"SIGBUS"}
for prefix in ("fragmentation", "gc-model", "patch"):
    assert any(row.startswith(prefix + "\t") and row.endswith("\tOK") for row in lines), prefix

volumes = (16384, 1 << 20, 8 << 20, 64 << 20, 256 << 20, 512 << 20)
for length in volumes:
    for phase in ("reserved", "writable", "touched", "reclaimed"):
        writable, _, _, _, _, _, _, resident_pages, dirty_pages = memory["volume-" + phase, 0, length]
        assert writable == (length if phase in {"writable", "touched"} else 0), (length, phase)
        if phase == "touched":
            assert 0 < dirty_pages <= resident_pages <= length // 16384, length
        else:
            assert resident_pages == dirty_pages == 0, (length, phase)
assert memory["gc-model-old-reclaimed", 0, 16384][-2:] == [0, 0]
assert memory["fragment-reclaimed", 0, 32 << 20][-2:] == [0, 0]

profiles = {(base, 256 << 10, 2 if mode == "concurrent" else 1, mode)
            for base in released for mode in ("dependent", "independent", "concurrent", "pressure")}
profiles.update((448, size, 1, mode) for size in volumes[:-1] for mode in ("dependent", "independent"))
profiles.update((448, 1 << 20, workers, "concurrent") for workers in (2, 4, 8, 16, 32))
expected = set()
for profile in profiles:
    base, _, _, mode = profile
    strategies = {"native", "fused", "add", "nullable", "stub"}
    if base == 448:
        strategies.add(f"orr{base}")
    if mode == "pressure":
        strategies.add("fused_spill")
    expected.update((*profile, strategy) for strategy in strategies)
assert samples.keys() == expected, expected - samples.keys()

with (output / "timings.tsv").open("w") as report:
    print("base_gib\tbytes\tworkers\tmode\tstrategy\tp25_ns\tp50_ns\tp75_ns", file=report)
    for key, results in sorted(samples.items()):
        assert set(results) == set(range(1, 10)), key
        values = list(results.values())
        p25, _, p75 = quantiles(values, n=4, method="inclusive")
        print(*key, f"{p25:.3f}", f"{median(values):.3f}", f"{p75:.3f}", sep="\t", file=report)
print(f"{sum(map(len, samples.values()))} medições verificadas, {len(memory)} amostras de memória")
print(output / "macos.tsv", output / "timings.tsv", sep="\n")
PY
