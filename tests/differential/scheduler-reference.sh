#!/bin/sh
# Compare scheduler.expected with the original libprocessgroup of Android 15 r1.
# Start the AVD and run "adb root" first. --capture rewrites the file.
set -eu
cd "$(dirname "$0")/../.."
sh tests/fixtures/system-server/build-scheduler.sh
sh tests/differential/reference.sh check
adb="${ANDROID_HOME:-$HOME/Library/Android/sdk}/platform-tools/adb -s $(sh tests/differential/reference.sh serial)"
test "$($adb shell id -u)" = 0 || { echo "the reference needs root: run adb root" >&2; exit 1; }
guest=/data/local/tmp/aether-diff
observed=target/differential/aet-030/scheduler-reference.out
$adb shell mkdir -p "$guest"
$adb push target/differential/aet-030/scheduler-reference "$guest/" > /dev/null
$adb shell "$guest/scheduler-reference" | sed -n 's/^profile: //p' > "$observed"
test "$(wc -l < "$observed")" -eq 54
if [ "${1:-}" = --capture ]; then cp "$observed" tests/differential/scheduler.expected; fi
diff -u tests/differential/scheduler.expected "$observed"
echo "scheduler: 54 profiles of the reference"
