#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."
. tests/fixtures/ndk.sh

[ "$#" -eq 1 ] || { echo "usage: $0 NEW_LOG_DIRECTORY" >&2; exit 2; }
logs=$1
mkdir -p target/differential/aet-030
mkdir "$logs"
probe=target/differential/aet-030/ashmem-probe
"$ndk_bin/clang" --target=aarch64-linux-android35 -O2 -fPIE -pie -Wall -Wextra -Werror \
    -Wl,-z,now,-z,max-page-size=16384,--build-id=sha1 \
    tests/fixtures/system-server/ashmem_probe.c -o "$probe"
shasum -a 256 "$probe"

tests/differential/reference.sh check
serial=$(tests/differential/reference.sh serial)
adb="$sdk_root/platform-tools/adb"
remote="/data/local/tmp/aether-ashmem-$$"
trap '"$adb" -s "$serial" shell rm -f "$remote"' EXIT
"$adb" -s "$serial" push "$probe" "$remote"
target_digest=$("$adb" -s "$serial" shell sha256sum "$remote")
test "${target_digest%% *}" = "$(shasum -a 256 "$probe" | cut -d' ' -f1)"
"$adb" -s "$serial" shell chmod 700 "$remote"
"$adb" -s "$serial" shell "$remote" > "$logs/android.stdout" 2> "$logs/android.stderr"

cargo test --locked --no-default-features --release --test differential --no-run --message-format=json \
    > "$logs/cargo.jsonl"
driver=$(python3 -c 'import json, sys
for line in sys.stdin:
    row = json.loads(line)
    if row.get("executable") and row["target"]["name"] == "differential":
        print(row["executable"])
' < "$logs/cargo.jsonl")
test -x "$driver"
uuidgen | tr '[:upper:]' '[:lower:]' > "$logs/boot-id"
"$driver" linux-launch ashmem-probe "$logs/boot-id" > "$logs/host.stdout" 2> "$logs/host.stderr"
grep '^ashmem:' "$logs/host.stdout" > "$logs/host.result"
cmp "$logs/android.stdout" "$logs/host.result"
cat "$logs/host.result"
