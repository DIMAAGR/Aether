#!/bin/sh
# Compare health.expected with the original battery HAL of Android 15 r1.
# Start the AVD and run "adb root" first. --capture rewrites the file.
set -eu
cd "$(dirname "$0")/../.."
sh tests/differential/reference.sh check
adb="${ANDROID_HOME:-$HOME/Library/Android/sdk}/platform-tools/adb -s $(sh tests/differential/reference.sh serial)"
test "$($adb shell id -u)" = 0 || { echo "the reference needs root: run adb root" >&2; exit 1; }
observed=target/differential/aet-030/health-reference.out
# Each answer is its code and its words. 16777214 and 16777215 are the hash and
# the version of the interface, and 99 is not a method.
for code in 4 5 6 7 8 9 10 11 12 14 15 99 16777214 16777215; do
    $adb shell service call android.hardware.health.IHealth/default "$code" |
        sed -e 's/^Result: Parcel(//' -e 's/^0x[0-9a-f]*: //' -e "s/'.*//" -e 's/^Error: 0x[0-9a-f]*\([0-9a-f]\{8\}\) .*/error \1/' |
        tr -s '\t\r\n ' ' ' | sed -e "s/^ */$code /" -e 's/ *$//'
    echo
done > "$observed"
test "$(wc -l < "$observed")" -eq 14
if [ "${1:-}" = --capture ]; then cp "$observed" tests/differential/health.expected; fi
diff -u tests/differential/health.expected "$observed"
echo "health: 14 answers of the reference"
