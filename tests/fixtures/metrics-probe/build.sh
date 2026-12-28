#!/bin/sh
# Build and sign the probe that tells the sizes an app sees. The key is made
# for this build and thrown away.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
out=${1:?usage: build.sh OUTPUT_DIR}
. "$here/../ndk.sh"
tools="$sdk_root/build-tools/36.1.0"
platform="$sdk_root/platforms/android-35/android.jar"
work=$(mktemp -d "${TMPDIR:-/tmp}/aether-metrics.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/classes" "$work/dex" "$out"
"$tools/aapt2" link -I "$platform" --manifest "$here/AndroidManifest.xml" --version-code 1 --version-name 1.0 \
    -o "$work/first.apk"
javac --release 11 -Xlint:all,-options -Werror -cp "$platform" -d "$work/classes" "$here"/src/org/example/metrics/*.java
"$tools/d8" --release --min-api 35 --lib "$platform" --output "$work/dex" "$work"/classes/org/example/metrics/*.class
touch -t 198001010000 "$work/dex/classes.dex" && chmod 644 "$work/dex/classes.dex"
(cd "$work/dex" && zip -q -X -D "$work/first.apk" classes.dex)
"$tools/zipalign" -f -P 16 4 "$work/first.apk" "$work/unsigned.apk"
keytool -genkeypair -keystore "$work/key.p12" -storetype PKCS12 -storepass fixture -alias fixture -keyalg EC \
    -validity 30 -dname "CN=Aether disposable fixture" >/dev/null 2>&1
"$tools/apksigner" sign --ks "$work/key.p12" --ks-pass pass:fixture --min-sdk-version 35 \
    --v4-signing-enabled false --out "$out/metrics-probe.apk" "$work/unsigned.apk"
(cd "$work" && shasum -a 256 unsigned.apk | tee unsigned.sha256)
if [ -f "$here/sha256.lock" ]; then cmp "$work/unsigned.sha256" "$here/sha256.lock"; fi
