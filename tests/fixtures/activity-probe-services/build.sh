#!/bin/sh
# Isolated own-app variant. Reuse the original manifest, resources and Application.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
case "${1:-services}" in
    services) ;;
    denials) here="$here/../activity-probe-denials" ;;
    *) exit 2 ;;
esac
base="$here/../activity-probe"
sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}
tools="$sdk/build-tools/36.1.0"
platform="$sdk/platforms/android-35/android.jar"
out="$here/build"
work=$(mktemp -d "${TMPDIR:-/tmp}/aether-activity-services.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/java" "$work/classes" "$work/dex" "$out"
"$tools/aapt2" compile --dir "$base/res" -o "$work/resources.zip"
"$tools/aapt2" link -I "$platform" --manifest "$base/AndroidManifest.xml" \
    --min-sdk-version 35 --target-sdk-version 35 --version-code 1 --version-name 1.0 \
    --java "$work/java" -o "$work/unaligned.apk" "$work/resources.zip"
javac --release 11 -cp "$platform" -d "$work/classes" \
    "$here/src/dev/aether/activityprobe/ProbeActivity.java" \
    "$base/src/dev/aether/activityprobe/ProbeApplication.java" \
    "$work/java/dev/aether/activityprobe/R.java"
"$tools/d8" --release --min-api 35 --lib "$platform" --output "$work/dex" \
    "$work/classes/dev/aether/activityprobe/"*.class
(
    cd "$work/dex"
    TZ=UTC touch -t 198001010000 classes.dex
    TZ=UTC zip -q -X -D "$work/unaligned.apk" classes.dex
)
"$tools/zipalign" -f -P 16 4 "$work/unaligned.apk" "$out/activity-probe-unsigned.apk"
shasum -a 256 "$out/activity-probe-unsigned.apk"
