#!/bin/sh
# Prova AET-019 com o DEX original, o vDSO e o fallback do Bionic pinado.
set -eu
cd "$(dirname "$0")/../.."
. tests/fixtures/ndk.sh
out=target/differential/aet-019
mkdir -p "$out"
tests/differential/art-reference.sh clock
python3 - target/differential/art/reference/clock.trace <<'PY'
import ast
from collections import defaultdict
from pathlib import Path
import re
import sys

trace = Path(sys.argv[1]).read_text()
maps = defaultdict(list)
for tid, chunk in re.findall(
    r'^\d+\s+\[[\da-f]+\] read\(\d+</proc/(\d+)/maps>, ("(?:[^"\\]|\\.)*"), \d+\) = \d+$',
    trace, re.M,
):
    maps[tid].append(ast.literal_eval(chunk))
calls = re.findall(
    r'^(\d+)\s+\[([\da-f]+)\] clock_gettime\(CLOCK_PROCESS_CPUTIME_ID, .*\) = 0$',
    trace, re.M,
)
assert len(calls) >= 2, "faltam chamadas observadas do DEX Probe"
for tid, after in calls:
    pc = int(after, 16) - 4
    regions = re.findall(r'^([\da-f]+)-([\da-f]+) r-xp .* \[vdso\]$', ''.join(maps[tid]), re.M)
    offsets = {pc - int(lo, 16) for lo, hi in regions if int(lo, 16) <= pc < int(hi, 16)}
    assert offsets == {0x418}, (tid, after, offsets)
print(f"DEX Probe: {len(calls)} chamadas CPU confirmadas em [vdso]+0x418")
PY

elf="$out/clock-contract"
"$ndk_bin/clang" --target="aarch64-linux-android$API_LEVEL" -O2 -fPIE -pie -ffreestanding \
    -fvisibility=hidden -fno-stack-protector -nostdlib -Wall -Wextra -Werror \
    -Wl,-e,_start,-z,now,-z,max-page-size=16384,--build-id=sha1,--dynamic-linker,/system/bin/linker64 \
    tests/fixtures/process-entry/start.S tests/fixtures/dex-probe/clock_contract.c -lc -o "$elf"
digest=194f34c8182b9c023f0fa2a58db3bcee77c4191345f3d9e0c2ca6c19d5eac4eb
printf '%s  %s\n' "$digest" "$elf" | shasum -a 256 -c -
serial=$(tests/differential/reference.sh serial)
adb="$sdk_root/platform-tools/adb"
guest=/data/local/tmp/aether-diff/clock-contract
"$adb" -s "$serial" push "$elf" "$guest"
guest_digest=$("$adb" -s "$serial" shell "sha256sum '$guest'")
test "${guest_digest%% *}" = "$digest"
"$adb" -s "$serial" shell "chmod 755 '$guest' && timeout -k 2 15 '$guest'" > "$out/android.stdout"

if [ ! -f target/differential/bionic/files/manifest.txt ]; then
    tests/differential/run.sh --no-start entry_bionic
fi
libc=target/differential/bionic/libc.so
libc_digest=$(awk '$2 ~ /\/libc\.so$/ { print $1 }' tests/differential/bionic.lock)
printf '%s  %s\n' "$libc_digest" "$libc" | shasum -a 256 -c -
"$ndk_bin/llvm-objdump" -d --disassemble-symbols=__clock_gettime "$libc" > "$out/bionic-clock.asm"
grep -Eq 'bec04:[[:space:]]+d4000001[[:space:]]+svc[[:space:]]+#0' "$out/bionic-clock.asm"
cargo test --locked --test differential --no-run --message-format=json > "$out/driver.json"
driver=$(python3 -c 'import json, sys
print(next(row["executable"] for row in map(json.loads, sys.stdin)
           if row.get("executable") and row["target"]["name"] == "differential"))' < "$out/driver.json")
"$driver" linux-launch art-clock > "$out/macos.stdout" 2> "$out/macos.stderr"
expected='clock_cpu: 0 EFAULT timespec=16 canaries=ok advance=ok signal=resumed'
ticks='clock_ticks: AT_CLKTCK=100 sysconf=100'
grep -Fxq "$ticks" "$out/macos.stdout"
printf '%s\n' "$ticks" 'clock_route: vDSO +0x418 svc #0' "$expected" | cmp - "$out/android.stdout"
grep -Fxq "sha256: $digest" "$out/macos.stdout"
grep -Fxq 'clock_route: no AT_SYSINFO_EHDR' "$out/macos.stdout"
grep -Fxq "$expected" "$out/macos.stdout"
grep '^linux: nr=113 ' "$out/macos.stderr" | tail -n 3 > "$out/clock-results.txt"
printf '%s\n' 'linux: nr=113 retorno=0x0' 'linux: nr=113 retorno=0xfffffffffffffff2' \
    'linux: nr=113 retorno=0x0' |
    cmp - "$out/clock-results.txt"
grep -Fxq 'linux: exit_group=0' "$out/macos.stderr"
printf '%s\n' "$expected"
