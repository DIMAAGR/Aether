#!/bin/sh
# Stage the unsigned fixture only. Signing is separate and uses the lab identity.
set -eu
umask 077
here=$(cd "$(dirname "$0")" && pwd)
sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}
tools="$sdk/build-tools/36.1.0"
platform="$sdk/platforms/android-35/android.jar"
output=${1:?supply a new unsigned APK path in the lab input directory}
if [ -e "$output" ] || [ -L "$output" ]; then
    echo "Refusing to replace an existing artifact" >&2
    exit 1
fi
work=$(mktemp -d "${TMPDIR:-/tmp}/aether-grants.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir "$work/classes" "$work/dex"
"$tools/aapt2" link -I "$platform" --manifest "$here/AndroidManifest.xml" \
    --min-sdk-version 35 --target-sdk-version 35 --version-code 1 --version-name 1.0 \
    -o "$work/unsigned.apk"
javac --release 11 -cp "$platform" -d "$work/classes" "$here/GrantActivity.java"
"$tools/d8" --release --min-api 35 --lib "$platform" --output "$work/dex" \
    "$work"/classes/dev/aether/documentgrants/*.class
(
    cd "$work/dex"
    touch -t 198001010000 classes.dex
    zip -q -X -D "$work/unsigned.apk" classes.dex
)
"$tools/zipalign" -P 16 4 "$work/unsigned.apk" "$output"
shasum -a 256 "$output"
