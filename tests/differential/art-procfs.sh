#!/bin/sh
# Mesma fixture Bionic para procfs sob Android e sob Aether.
set -eu
cd "$(dirname "$0")/../.."
case "$#:${1:-}" in
    0:)
        profile=procfs
        expected=e3107dca11d8d743aca77e02caa499d8fc248f7c4324c2a6ca6655751e01985d
        ;;
    1:memory)
        profile=procfs-memory
        expected=7fa0783aa4d272bdcaa386a39d6578fce69bec68b16d1bce5f1acb27f7a2b448
        ;;
    *) echo "uso: $0 [memory]" >&2; exit 2 ;;
esac
out=target/differential/art/$profile
mkdir -p "$out"
tests/fixtures/procfs/build.sh "$@"
elf=tests/fixtures/procfs/build/$profile-probe
printf '%s  %s\n' "$expected" "$elf" | shasum -a 256 -c -
tests/differential/reference.sh check
serial=$(tests/differential/reference.sh serial)
sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}
adb() { "$sdk/platform-tools/adb" -s "$serial" "$@"; }
guest=/data/local/tmp/aether-diff/$profile-probe
adb shell "mkdir -p '${guest%/*}'"
adb push "$elf" "$guest"
remote=$(adb shell "sha256sum '$guest'")
test "${remote%% *}" = "$expected"
adb shell "chmod 755 '$guest' && timeout -k 2 30 '$guest'" > "$out/android.stdout" 2> "$out/android.stderr"
if [ ! -f target/differential/bionic/files/manifest.txt ]; then
    tests/differential/run.sh --no-start entry_bionic
fi
cargo test --release --locked --no-default-features --test differential --no-run --message-format=json > "$out/driver.jsonl"
driver=$(python3 -c 'import json,sys; print(next(r["executable"] for r in map(json.loads,sys.stdin)
    if r.get("executable") and r["target"]["name"]=="differential"))' < "$out/driver.jsonl")
python3 - "$driver" "$out" "$profile" <<'PYRUN'
from pathlib import Path
import subprocess
import sys

driver, out, profile = sys.argv[1], Path(sys.argv[2]), sys.argv[3]
with (out / "aether.stdout").open("wb") as stdout, (out / "aether.stderr").open("wb") as stderr:
    subprocess.run([driver, "linux-launch", profile], stdout=stdout, stderr=stderr, check=True, timeout=30)
PYRUN
grep -Fxq "sha256: $expected" "$out/aether.stdout"
grep -Fxq "linux: exit_group=0" "$out/aether.stderr"
grep -E '^(procfs|threads|memory):' "$out/aether.stdout" | cmp - "$out/android.stdout"
cat "$out/android.stdout"
