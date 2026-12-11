#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."
. tests/fixtures/ndk.sh

[ "$#" -eq 1 ] || { echo "usage: $0 NEW_LOG_DIRECTORY" >&2; exit 2; }
logs=$1
mkdir -p target/differential/aet-030
mkdir "$logs"
probe=target/differential/aet-030/wake-alarm-probe
"$ndk_bin/clang" --target=aarch64-linux-android35 -O2 -fPIE -pie -Wall -Wextra -Werror \
    -Wl,-z,now,-z,max-page-size=16384,--build-id=sha1 \
    tests/fixtures/system-server/wake_alarm_probe.c -o "$probe"
shasum -a 256 "$probe"

tests/differential/reference.sh check
serial=$(tests/differential/reference.sh serial)
adb="$sdk_root/platform-tools/adb"
remote="/data/local/tmp/aether-wake-alarm-$$"
trap '"$adb" -s "$serial" shell rm -f "$remote"' EXIT
"$adb" -s "$serial" push "$probe" "$remote"
digest=$("$adb" -s "$serial" shell sha256sum "$remote")
test "${digest%% *}" = "$(shasum -a 256 "$probe" | cut -d' ' -f1)"
"$adb" -s "$serial" shell chmod 755 "$remote"
case $("$adb" -s "$serial" shell id -u) in
    0) "$adb" -s "$serial" shell su 2000 "$remote" > "$logs/android.stdout" 2> "$logs/android.stderr" ;;
    2000) "$adb" -s "$serial" shell "$remote" > "$logs/android.stdout" 2> "$logs/android.stderr" ;;
    *) echo "the reference must run the probe as shell" >&2; exit 1 ;;
esac

cargo test --locked --no-default-features --release --test differential --no-run --message-format=json \
    > "$logs/cargo.jsonl"
driver=$(python3 -c 'import json, sys
for line in sys.stdin:
    row = json.loads(line)
    if row.get("executable") and row["target"]["name"] == "differential":
        print(row["executable"])
' < "$logs/cargo.jsonl")
test -x "$driver"
"$driver" linux-launch wake-alarm-probe > "$logs/host.stdout" 2> "$logs/host.stderr"
grep '^timerfd:' "$logs/host.stdout" > "$logs/host.result"
cmp "$logs/android.stdout" "$logs/host.result"
cat "$logs/host.result"
