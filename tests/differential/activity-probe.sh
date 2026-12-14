#!/bin/sh
# Exercise real Android framework lifecycle on the locked 16 KiB reference.
set -eu
cd "$(dirname "$0")/../.."

fixture=tests/fixtures/activity-probe
out=target/differential/activity-probe
installer=
reuse=
trace=
case "$#" in
    0) ;;
    3) [ "$1" = "--installer" ] && [ -n "$3" ] || exit 2
       installer=yes; out=$2; reuse=$3 ;;
    2) case "$1" in
           --trace) trace=yes ;;
           --installer) installer=yes ;;
           *) exit 2 ;;
       esac
       out=$2 ;;
    *) echo "usage: $0 [--trace|--installer NEW_OUTPUT_DIRECTORY] [PINNED_SIGNED_SHA256]" >&2; exit 2 ;;
esac
if [ -n "$reuse" ]; then
    test "$(shasum -a 256 "$out/activity-probe.apk" | cut -d' ' -f1)" = "$reuse"
elif [ -n "$trace$installer" ]; then
    mkdir -p "$(dirname "$out")"
    mkdir "$out"
else
    mkdir -p "$out"
fi
"$fixture/build.sh"
tests/differential/reference.sh check
serial=$(tests/differential/reference.sh serial)
sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}
tools="$sdk/build-tools/36.1.0"
adb="$sdk/platform-tools/adb"
package=dev.aether.activityprobe
unsigned="$fixture/build/activity-probe-unsigned.apk"
(cd "$fixture/build" && shasum -a 256 -c ../sha256.lock)
work=$(mktemp -d "${TMPDIR:-/tmp}/aether-activity-sign.XXXXXXXX")
installed=
remote=
tracing=
cleanup() {
    case "${remote:-}" in /data/local/tmp/aether-launch.????????) "$adb" -s "$serial" shell rm -f "$remote" ;; esac
    if [ -n "$tracing" ]; then
        "$adb" -s "$serial" shell atrace --async_stop > "$out/atrace.partial" || true
    fi
    if [ -n "$installed" ]; then "$adb" -s "$serial" uninstall "$package" > "$out/uninstall.log"; fi
    rm -rf "$work"
}
trap cleanup EXIT
if "$adb" -s "$serial" shell pm path "$package" | grep -q '^package:'; then
    echo "erro: o Activity Probe já está instalado na referência" >&2
    exit 1
fi
# The disposable test key has no role in APK admission or distribution.
if [ -z "$reuse" ]; then
keytool -genkeypair -keystore "$work/probe.p12" -storetype PKCS12 -storepass aether-probe \
    -keyalg EC -alias activity-probe -dname 'CN=Aether Activity Test' -validity 2
"$tools/apksigner" sign --ks "$work/probe.p12" --ks-pass pass:aether-probe \
    --out "$out/activity-probe.apk" "$unsigned"
fi
"$tools/apksigner" verify --min-sdk-version 35 --print-certs "$out/activity-probe.apk"
shasum -a 256 "$out/activity-probe.apk"
"$tools/aapt2" dump badging "$out/activity-probe.apk" > "$out/badging.txt"
if [ -n "$installer" ]; then
    sh tests/differential/install-activity.sh "$out"
else
    "$adb" -s "$serial" install --no-incremental "$out/activity-probe.apk"
fi
installed=yes
if [ -n "$trace" ]; then
    tests/differential/reference.sh info > "$out/reference.txt"
    "$adb" -s "$serial" shell atrace --list_categories > "$out/atrace-categories.txt"
    "$adb" -s "$serial" shell ps -A -T -o PID,TID,NAME > "$out/threads-before.txt"
    "$adb" -s "$serial" shell dumpsys package "$package" > "$out/package.txt"
    tracing=yes
    "$adb" -s "$serial" shell atrace --async_start -b 8192 -a "$package"         aidl am wm res binder_driver > "$out/atrace-start.stdout" 2> "$out/atrace-start.stderr"
fi
# Both launches can finish in one wall-clock second. Rounding down can
# admit an earlier destroy and terminate collection before this launch.
device_timestamp() {
    stamp=$("$adb" -s "$serial" shell "date '+%m-%d %H:%M:%S.%N'" | tr -d '\r')
    printf '%s\n' "$stamp" | grep -Ex '[0-9]{2}-[0-9]{2} [0-9]{2}:[0-9]{2}:[0-9]{2}\.[0-9]{9}'
}
start=$(device_timestamp)
printf '%s\n' "$start" > "$out/start.timestamp"
"$adb" -s "$serial" shell am start -W -n "$package/.ProbeActivity" \
    -a "$package.RUN" -d 'aether-probe://activity/open' --es probe first \
    > "$out/start.stdout"
grep -Fxq "Status: ok" "$out/start.stdout"
cat "$out/start.stdout"
for attempt in 1 2 3 4 5 6 7 8 9 10; do
    "$adb" -s "$serial" logcat -d -v raw -T "$start" 'AetherActivityProbe:I' '*:S' > "$out/logcat.txt"
    sed '/^--------- beginning of /d' "$out/logcat.txt" > "$out/events.txt"
    if grep -Fxq 'destroy finishing=true' "$out/events.txt"; then break; fi
    sleep 1
done
if [ -n "$trace" ]; then
    "$adb" -s "$serial" shell atrace --async_stop > "$out/atrace.txt" 2> "$out/atrace-stop.stderr"
    tracing=
    "$adb" -s "$serial" shell ps -A -T -o PID,TID,NAME > "$out/threads-after.txt"
    "$adb" -s "$serial" logcat -d -v threadtime -T "$start" 'AetherActivityProbe:I' '*:S'         > "$out/attributed-events.txt"
fi
diff -u "$fixture/events.expected" "$out/events.txt"
cat "$out/events.txt"
if [ -n "$trace" ]; then
    python3 tests/differential/activity-binder-trace.py "$out"
fi

# Independent shell Binder launch, after the unchanged am start -W oracle.
if [ -n "$installer" ]; then
    "$adb" -s "$serial" shell am force-stop --user 0 "$package"
    cert=$("$tools/apksigner" verify --min-sdk-version 35 --print-certs "$out/activity-probe.apk" |
        sed -n 's/^Signer #1 certificate SHA-256 digest: //p')
    test "${#cert}" = 64
    remote=$("$adb" -s "$serial" shell mktemp /data/local/tmp/aether-launch.XXXXXXXX)
    case "$remote" in /data/local/tmp/aether-launch.????????) ;; *) exit 1 ;; esac
    "$adb" -s "$serial" push "$out/classes.dex" "$remote"
    "$adb" -s "$serial" shell chmod 400 "$remote"
    binder_start() {
        "$adb" -s "$serial" shell "CLASSPATH=$remote app_process /system/bin InstallActivityProbe launch $1"
    }
    if binder_start 0000000000000000000000000000000000000000000000000000000000000000 > "$out/invalid-signer.log" 2>&1; then
        echo "unexpected acceptance of wrong signer" >&2
        exit 1
    fi
    grep -F 'SecurityException: unexpected installed signer' "$out/invalid-signer.log"
    start=$(device_timestamp)
    printf '%s\n' "$start" > "$out/binder-start.timestamp"
    binder_start "$cert"
    for attempt in 1 2 3 4 5 6 7 8 9 10; do
        "$adb" -s "$serial" logcat -d -v raw -T "$start" 'AetherActivityProbe:I' '*:S' > "$out/binder-logcat.txt"
        sed '/^--------- beginning of /d' "$out/binder-logcat.txt" > "$out/binder-events.txt"
        if grep -Fxq 'destroy finishing=true' "$out/binder-events.txt"; then break; fi
        sleep 1
    done
    "$adb" -s "$serial" logcat -d -v threadtime -v usec -T "$(cat "$out/start.timestamp")" \
        'AetherActivityProbe:I' '*:S' > "$out/both-launches.txt"
    diff -u "$fixture/events.expected" "$out/binder-events.txt"
    cat "$out/binder-events.txt"
fi
