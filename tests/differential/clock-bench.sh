#!/bin/sh
# AET-096: same ARM64 ELF and paired control loop on the Aether and Android runners.
set -eu
cd "$(dirname "$0")/../.."
. tests/fixtures/ndk.sh
out=target/differential/aet-096
physical=
host_only=
case "$#:${1:-}" in
    0:) ;;
    1:--host-only) host_only=1; out=target/differential/aet-096-host ;;
    2:--serial) physical=$2; test -n "$physical"; out=target/differential/aet-096-physical-contract ;;
    *) echo "uso: $0 [--host-only | --serial SERIAL]" >&2; exit 2 ;;
esac
mkdir -p "$out"
if [ -n "$host_only" ]; then
    mkdir -p target/differential/aet-096
    elf=target/differential/aet-096/clock-bench
else
    elf="$out/clock-bench"
fi
"$ndk_bin/clang" --target="aarch64-linux-android$API_LEVEL" -O2 -fPIE -pie -ffreestanding \
    -fvisibility=hidden -fno-stack-protector -nostdlib -Wall -Wextra -Werror \
    -Wl,-e,_start,-z,now,-z,max-page-size=16384,--build-id=sha1,--dynamic-linker,/system/bin/linker64 \
    tests/fixtures/process-entry/start.S tests/fixtures/dex-probe/clock_bench.c -lc -o "$elf"
digest=3221fabfe6cf5a4ff90fe62ad5da846ae63f139905787bc4f87a10145db948b0
printf '%s  %s\n' "$digest" "$elf" | shasum -a 256 -c -
if [ -z "$host_only" ]; then
    adb="$sdk_root/platform-tools/adb"
    if [ -n "$physical" ]; then
        serial=$physical
        workspace=$("$adb" -s "$serial" shell mktemp -d /data/local/tmp/aether-clock.XXXXXXXX)
        case "$workspace" in /data/local/tmp/aether-clock.*) ;; *) exit 1 ;; esac
        trap '"$adb" -s "$serial" shell rm -rf -- "$workspace"' EXIT
        guest="$workspace/clock-bench"
    else
        tests/differential/reference.sh check
        serial=$(tests/differential/reference.sh serial)
        test -n "$serial"
        guest=/data/local/tmp/aether-diff/clock-bench
    fi
    "$adb" -s "$serial" push "$elf" "$guest"
    guest_digest=$("$adb" -s "$serial" shell "sha256sum '$guest'")
    test "${guest_digest%% *}" = "$digest"
    "$adb" -s "$serial" shell "chmod 755 '$guest' && timeout -k 2 60 '$guest'" > "$out/android.tsv"
    "$adb" -s "$serial" shell "timeout -k 2 15 '$guest' invalid"
    "$adb" -s "$serial" shell "timeout -k 2 15 '$guest' pending syscall"
fi
if [ -z "$physical" ]; then
    cargo test --locked --test differential --release --no-run --message-format=json > "$out/driver.json"
    driver=$(python3 -c 'import json, sys
print(next(row["executable"] for row in map(json.loads, sys.stdin)
           if row.get("executable") and row["target"]["name"] == "differential"))' < "$out/driver.json")
    "$driver" linux-launch clock-bench --no-trace > "$out/aether.tsv" 2> "$out/aether.stderr"
    grep -Fxq 'linux: exit_group=0' "$out/aether.stderr"
    grep -q '^medição: execução do bootstrap ns ' "$out/aether.stderr"
    for mode in trace no-trace; do
        set --
        if [ "$mode" = no-trace ]; then set -- --no-trace; fi
        "$driver" linux-launch clock-bench "$@" invalid > "$out/invalid-$mode.stdout" 2> "$out/invalid-$mode.stderr"
        grep -Fxq 'linux: exit_group=0' "$out/invalid-$mode.stderr"
        status=0
        "$driver" linux-launch clock-bench "$@" pending > "$out/pending-$mode.stdout" 2> "$out/pending-$mode.stderr" || status=$?
        test "$status" -eq 3
        grep -q '^linux: syscall pendente nr=1023 ' "$out/pending-$mode.stderr"
    done
fi
python3 - "$out" "$physical" "$host_only" <<'PY'
from pathlib import Path
from statistics import median
import sys

root = Path(sys.argv[1])
clocks = [0, 1, 2, 3, 6, 7]
print("ambiente\tclockid\tamostras\tmediana_ns\tmín_ns\tmáx_ns")
platforms = ("android",) if sys.argv[2] else ("aether", "android")
if sys.argv[3]:
    platforms = ("aether",)
for platform in platforms:
    groups = {clock: [] for clock in clocks}
    for line in (root / f"{platform}.tsv").read_text().splitlines():
        if "\t" not in line:
            continue
        clock, sample, count, control, measured = map(int, line.split("\t"))
        results = groups[clock]
        assert sample == len(results) and count == 200_000 and measured > control > 0
        results.append((measured - control) / count)
    for clock, values in groups.items():
        assert len(values) == 7
        print(f"{platform}\t{clock}\t{len(values)}\t{median(values):.2f}\t{min(values):.2f}\t{max(values):.2f}")
PY
