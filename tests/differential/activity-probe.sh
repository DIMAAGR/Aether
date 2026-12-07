#!/bin/sh
# Exercise real Android framework lifecycle on the locked 16 KiB reference.
set -eu
cd "$(dirname "$0")/../.."

fixture=tests/fixtures/activity-probe
out=target/differential/activity-probe
mkdir -p "$out"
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
cleanup() {
    if [ -n "$installed" ]; then "$adb" -s "$serial" uninstall "$package" > "$out/uninstall.log"; fi
    rm -rf "$work"
}
trap cleanup EXIT
if "$adb" -s "$serial" shell pm path "$package" | grep -q '^package:'; then
    echo "erro: o Activity Probe já está instalado na referência" >&2
    exit 1
fi
# The disposable test key has no role in APK admission or distribution.
keytool -genkeypair -keystore "$work/probe.p12" -storetype PKCS12 -storepass aether-probe \
    -keyalg EC -alias activity-probe -dname 'CN=Aether Activity Test' -validity 2
"$tools/apksigner" sign --ks "$work/probe.p12" --ks-pass pass:aether-probe \
    --out "$out/activity-probe.apk" "$unsigned"
"$tools/apksigner" verify --min-sdk-version 35 --print-certs "$out/activity-probe.apk"
shasum -a 256 "$out/activity-probe.apk"
"$tools/aapt2" dump badging "$out/activity-probe.apk" > "$out/badging.txt"
"$adb" -s "$serial" install --no-incremental "$out/activity-probe.apk"
installed=yes
start=$("$adb" -s "$serial" shell "date '+%m-%d %H:%M:%S.000'" | tr -d '\r')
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
diff -u "$fixture/events.expected" "$out/events.txt"
cat "$out/events.txt"
