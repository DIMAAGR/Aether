#!/bin/sh
# Produce four independent APKs using only Android SDK APIs.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}
tools="$sdk/build-tools/36.1.0"
platform="$sdk/platforms/android-35/android.jar"
work=$(mktemp -d "${TMPDIR:-/tmp}/aether-visual.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
out="$here/build"
mkdir -p "$out"
for label in Hello Counter Input Layout; do
    probe=$(printf '%s' "$label" | tr '[:upper:]' '[:lower:]')
    stage="$work/$probe"
    mkdir -p "$stage/classes" "$stage/dex"
    sed -e "s/@PACKAGE@/dev.aether.probes.$probe/" -e "s/@LABEL@/$label Probe/" \
        -e "s/@ACTIVITY@/${label}Activity/" "$here/AndroidManifest.xml.in" > "$stage/AndroidManifest.xml"
    "$tools/aapt2" link -I "$platform" --manifest "$stage/AndroidManifest.xml" \
        --min-sdk-version 35 --target-sdk-version 35 --version-code 1 --version-name 1.0 \
        -o "$stage/base.apk"
    javac --release 11 -cp "$platform" -d "$stage/classes" \
        "$here/src/dev/aether/visualprobes/${label}Activity.java"
    "$tools/d8" --release --min-api 35 --lib "$platform" --output "$stage/dex" \
        "$stage/classes/dev/aether/visualprobes/${label}Activity.class"
    (
        cd "$stage/dex"
        touch -t 198001010000 classes.dex
        zip -q -X -D "$stage/base.apk" classes.dex
    )
    "$tools/zipalign" -f -P 16 4 "$stage/base.apk" "$out/$probe-unsigned.apk"
done
cd "$out"
shasum -a 256 ./*-unsigned.apk
if [ -f ../sha256.lock ]; then
    shasum -a 256 -c ../sha256.lock
fi
