#!/bin/sh
# Stage upstream inputs without changing the locked Android reference.
set -eu
cd "$(dirname "$0")/../.."
[ "$#" -eq 1 ] || { echo "usage: $0 NEW_OUTPUT_DIRECTORY" >&2; exit 2; }
out=$1
mkdir "$out"
tests/differential/reference.sh check
serial=$(tests/differential/reference.sh serial)
sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}
adb="$sdk/platform-tools/adb"
"$adb" -s "$serial" shell "test -d /system/bin"
mkdir -p "$out/directories/system/bin"
"$adb" -s "$serial" shell /system/bin/linker64 --list /system/bin/app_process64 \
    > "$out/reference-linker.stdout" 2> "$out/reference-linker.stderr"
"$adb" -s "$serial" shell "printenv BOOTCLASSPATH SYSTEMSERVERCLASSPATH" > "$out/classpaths.txt"
fetch() {
    path=$1
    pin=${2:-}
    name=$(basename "$path")
    before=$("$adb" -s "$serial" shell sha256sum "$path" | cut -d" " -f1)
    "$adb" -s "$serial" pull "$path" "$out/$name"
    host=$(shasum -a 256 "$out/$name" | cut -d" " -f1)
    after=$("$adb" -s "$serial" shell sha256sum "$path" | cut -d" " -f1)
    [ "$before" = "$host" ] && [ "$after" = "$host" ] &&
        { [ -z "$pin" ] || [ "$pin" = "$host" ]; } || {
        echo "reference asset changed: $path" >&2
        exit 1
    }
    printf "%s  %s\n" "$host" "$path" >> "$out/input.sha256"
}
for path in /system/bin/app_process64 \
            /linkerconfig/ld.config.txt \
            /system/framework/framework.jar \
            /system/framework/framework-res.apk \
            /system/framework/services.jar; do
    fetch "$path"
done
while read -r digest path _start _end; do
    case "$digest" in ''|'#'*) continue ;; esac
    fetch "$path" "$digest" </dev/null
done < tests/differential/activity-runtime-native.lock
