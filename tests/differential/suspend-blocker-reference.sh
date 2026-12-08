#!/bin/sh
# Exercise the public partial wake lock contract on the project's dedicated AVD.
set -eu
cd "$(dirname "$0")/../.."
tests/differential/reference.sh check
serial=$(tests/differential/reference.sh serial)
sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}
tools="$sdk/build-tools/36.1.0"
platform="$sdk/platforms/android-35/android.jar"
reference() { "$sdk/platform-tools/adb" -s "$serial" "$@"; }
fixture=tests/fixtures/suspend-blocker
package=dev.aether.powerprobe
if reference shell pm path "$package" | grep -q '^package:'; then
    echo "power fixture already present" >&2
    exit 1
fi
work=$(mktemp -d "${TMPDIR:-/tmp}/aether-power.XXXXXXXX")
installed=
cleanup() {
    if [ -n "$installed" ]; then reference uninstall "$package"; fi
    rm -rf "$work"
}
trap cleanup EXIT
mkdir "$work/classes" "$work/dex"
"$tools/aapt2" link -I "$platform" --manifest "$fixture/AndroidManifest.xml" \
    --min-sdk-version 35 --target-sdk-version 35 -o "$work/probe.apk"
javac --release 11 -cp "$platform" -d "$work/classes" "$fixture/ProbeReceiver.java"
"$tools/d8" --release --min-api 35 --lib "$platform" --output "$work/dex" \
    "$work/classes/dev/aether/powerprobe/ProbeReceiver.class"
(cd "$work/dex" && zip -q -X -D "$work/probe.apk" classes.dex)
"$tools/zipalign" -f -P 16 4 "$work/probe.apk" "$work/aligned.apk"
keytool -genkeypair -keystore "$work/key.p12" -storetype PKCS12 -storepass aether-probe \
    -keyalg EC -alias probe -dname 'CN=Aether Power Test' -validity 2
"$tools/apksigner" sign --ks "$work/key.p12" --ks-pass pass:aether-probe --out "$work/signed.apk" "$work/aligned.apk"
reference install --no-incremental "$work/signed.apk"
installed=yes
reference shell am start -W -n "$package/android.app.Activity"
change() {
    reference shell am broadcast --include-stopped-packages -n "$package/.ProbeReceiver" \
        --ei slot "$1" --ez acquire "$2"
}
observe() {
    reference shell dumpsys power > "$work/power"
    awk '/PARTIAL_WAKE_LOCK/ && /AetherPowerProbe\./ {print}' "$work/power"
    if grep -E "PARTIAL_WAKE_LOCK.*AetherPowerProbe.*DISABLED" "$work/power"; then
        echo "reference partial wake lock disabled by Android" >&2
        return 1
    fi
    observed=$(awk '/PARTIAL_WAKE_LOCK/ && /AetherPowerProbe\./ {print}' "$work/power" | sed -E 's/.*AetherPowerProbe\.([01]).*/\1/' | sort | tr -d '\n')
    test "$observed" = "$1"
    printf 'active partial wake locks by slot = [%s]\n' "$observed"
}
reference shell getenforce
reference shell service check android.system.suspend.ISystemSuspend/default
reference shell dumpsys power | awk '/PowerManagerService\.(Booting|WakeLocks|Display):/{print}'
observe ''
change 0 true
change 1 true
observe 01
change 0 false
observe 1
change 1 false
observe ''
change 0 true
observe 0
reference shell am force-stop "$package"
observe ''
