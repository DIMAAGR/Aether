#!/bin/sh
set -eu
cd "$(dirname "$0")/../../.."
. tests/fixtures/java-toolchain.sh
src=tests/fixtures/home-probe
out=${1:?expected fresh output directory}
mkdir "$out"
out=$(cd "$out" && pwd)
work=$(mktemp -d "${TMPDIR:-/tmp}/aether-home.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir "$work/classes" "$work/dex"
"$build_tools/aapt2" link -I "$android_jar" --manifest "$src/AndroidManifest.xml" \
    --min-sdk-version 35 --target-sdk-version 35 --version-code 1 --version-name 1 \
    -o "$work/base.apk"
"$javac" --release 11 -cp "$android_jar" -d "$work/classes" "$src/HomeActivity.java" "$src/WindowHomeActivity.java"
"$d8" --release --min-api 35 --lib "$android_jar" --output "$work/dex" \
    "$work/classes/dev/aether/home/"*.class
(cd "$work/dex" && touch -t 198001010000 classes.dex && zip -q -X -D "$work/base.apk" classes.dex)
"$build_tools/zipalign" -P 16 4 "$work/base.apk" "$out/unsigned.apk"
"$java_home/bin/keytool" -genkeypair -keystore "$work/test.p12" -storetype PKCS12 \
    -storepass aether-test -keypass aether-test -alias test -dname "CN=Aether Home Fixture" \
    -keyalg RSA -keysize 2048 -validity 2
"$build_tools/apksigner" sign --ks "$work/test.p12" --ks-pass pass:aether-test \
    --out "$out/home.apk" "$out/unsigned.apk"
"$build_tools/apksigner" verify --min-sdk-version 35 --print-certs "$out/home.apk"
shasum -a 256 "$out/unsigned.apk" "$out/home.apk"
