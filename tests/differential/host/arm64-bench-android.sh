#!/bin/sh
# AET-042 native Android companion. The paired Mac benchmark stays independent.
set -eu
cd "$(dirname "$0")/../../.."
if [ "$#" -ne 2 ] || [ "$1" != --serial ] || [ -z "$2" ]; then
    echo "uso: $0 --serial SERIAL" >&2
    exit 2
fi
serial=$2
. tests/fixtures/ndk.sh
adb="$sdk_root/platform-tools/adb"
out=target/differential/arm64-bench-android
mkdir -p "$out"
elf="$out/arm64-bench"
"$ndk_bin/clang" --target="aarch64-linux-android$API_LEVEL" -O2 -Wall -Wextra -Werror \
    -fPIE -pie -Wl,-z,max-page-size=16384 tests/fixtures/arm64-bench/android.c \
    tests/fixtures/arm64-bench/payload.S -o "$elf"
"$ndk_bin/llvm-readelf" -l "$elf" > "$out/program-headers.txt"
"$ndk_bin/llvm-objdump" -d --disassemble-symbols=aether_bench_echo,aether_bench_body "$elf"     > "$out/payload-disassembly.txt"
remote=$("$adb" -s "$serial" shell mktemp -d /data/local/tmp/aether-arm64.XXXXXXXX)
case "$remote" in /data/local/tmp/aether-arm64.*) ;; *) exit 1 ;; esac
trap '"$adb" -s "$serial" shell rm -rf -- "$remote"' EXIT
"$adb" -s "$serial" push "$elf" "$remote/arm64-bench"
expected=$(shasum -a 256 "$elf")
observed=$("$adb" -s "$serial" shell "sha256sum '$remote/arm64-bench'")
test "${expected%% *}" = "${observed%% *}"
printf '%s\n' "$expected"
"$adb" -s "$serial" shell "chmod 700 '$remote/arm64-bench' && timeout -k 2 90 '$remote/arm64-bench'" > "$out/samples.tsv"
python3 - "$out/samples.tsv" "$out/payload-disassembly.txt" <<'PY'
import csv
import hashlib
import re
from pathlib import Path
from statistics import median
import sys

disassembly = Path(sys.argv[2]).read_text()
for symbol, count, expected in [
    ("echo", 1, "110f46b5b35c069160560c6ad6786f647dd44e8760a52a46fc22dbbcd7630b91"),
    ("body", 13, "a28307252aa31366279b6626aab322215a79f822b959102503a0a4f16f823466"),
]:
    block = disassembly.split(f"<aether_bench_{symbol}>:", 1)[1]
    words = re.findall(r"^\s+[0-9a-f]+: ([0-9a-f]{8})\s", block, re.M)[:count]
    payload = b"".join(int(word, 16).to_bytes(4, "little") for word in words)
    assert hashlib.sha256(payload).hexdigest() == expected, symbol
with Path("tests/differential/resultados/aet-042-arm64.tsv").open() as source:
    expected = {(r["cenario"], r["rodada"]): r for r in csv.DictReader(source, delimiter="\t") if r["sessao"] == "1"}
with Path(sys.argv[1]).open() as source:
    rows = list(csv.DictReader(source, delimiter="\t"))
assert len(rows) == 80 == len({(r["cenario"], r["rodada"]) for r in rows})
for row in rows:
    reference = expected[row["cenario"], row["rodada"]]
    for key in ("chamadas", "iteracoes_por_chamada", "checksum"):
        assert row[key] == reference[key], (row, key)
for phase in ("entrada", "corpo"):
    values = [int(r["android_ns"])/(int(r["chamadas"])*int(r["iteracoes_por_chamada"]))
              for r in rows if r["cenario"] == phase]
    print(phase, len(values), "ns por unidade mediana/mín/máx", *(round(x, 3) for x in (median(values), min(values), max(values))))
PY
