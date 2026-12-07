#!/bin/sh
set -eu
cd "$(dirname "$0")/../../.."
sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}
out=target/differential/framework-probe
classes=$(mktemp -d "${TMPDIR:-/tmp}/aether-framework.XXXXXXXX")
trap 'rm -rf "$classes"' EXIT
mkdir -p "$out"
javac --release 11 -cp "$sdk/platforms/android-35/android.jar" -d "$classes" \
    tests/fixtures/framework-probe/FrameworkProbe.java
"$sdk/build-tools/36.1.0/d8" --debug --min-api 35 \
    --output "$out" "$classes/FrameworkProbe.class"
shasum -a 256 "$out/classes.dex"
