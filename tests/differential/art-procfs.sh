#!/bin/sh
# Mesma fixture Bionic para procfs sob Android e sob Aether.
set -eu
cd "$(dirname "$0")/../.."
out=target/differential/art/procfs
mkdir -p "$out"
tests/fixtures/procfs/build.sh
elf=tests/fixtures/procfs/build/procfs-probe
expected=e3107dca11d8d743aca77e02caa499d8fc248f7c4324c2a6ca6655751e01985d
printf '%s  %s\n' "$expected" "$elf" | shasum -a 256 -c -
tests/differential/reference.sh check
serial=$(tests/differential/reference.sh serial)
sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}
adb() { "$sdk/platform-tools/adb" -s "$serial" "$@"; }
guest=/data/local/tmp/aether-diff/procfs-probe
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
python3 - "$driver" "$out" <<'PYRUN'
from pathlib import Path
import subprocess
import sys

driver, out = sys.argv[1], Path(sys.argv[2])
with (out / "aether.stdout").open("wb") as stdout, (out / "aether.stderr").open("wb") as stderr:
    subprocess.run([driver, "linux-launch", "procfs"], stdout=stdout, stderr=stderr, check=True, timeout=30)
PYRUN
grep -Fxq "sha256: $expected" "$out/aether.stdout"
grep -Fxq "linux: exit_group=0" "$out/aether.stderr"
grep -E '^(procfs|threads):' "$out/aether.stdout" | cmp - "$out/android.stdout"
cat "$out/android.stdout"
