#!/bin/sh
# Build and sign the probe into the folder given. The key is made for this
# build and thrown away: nothing trusts it.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
out=${1:?usage: build.sh OUTPUT_DIR}
sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}
tools="$sdk/build-tools/36.1.0"
platform="$sdk/platforms/android-35/android.jar"
work=$(mktemp -d "${TMPDIR:-/tmp}/aether-processes.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir -p "$out" "$work/classes" "$work/dex"
"$tools/aapt2" link -I "$platform" --manifest "$here/AndroidManifest.xml" --min-sdk-version 35 \
    --target-sdk-version 35 --version-code 1 --version-name 1.0 -o "$work/base.apk"
javac --release 11 -cp "$platform" -d "$work/classes" "$here"/src/org/example/processes/*.java
"$tools/d8" --release --min-api 35 --lib "$platform" --output "$work/dex" "$work"/classes/org/example/processes/*.class
(cd "$work/dex" && touch -t 198001010000 classes.dex && chmod 644 classes.dex && zip -q -X -D "$work/base.apk" classes.dex)
"$tools/zipalign" -f -P 16 4 "$work/base.apk" "$work/unsigned.apk"
(cd "$work" && shasum -a 256 unsigned.apk | tee unsigned.sha256)
if [ -f "$here/sha256.lock" ]; then cmp "$work/unsigned.sha256" "$here/sha256.lock"; fi
keytool -genkeypair -keystore "$work/key.p12" -storetype PKCS12 -storepass fixture -alias fixture -keyalg EC \
    -validity 30 -dname "CN=Aether disposable Processes fixture" >/dev/null 2>&1
"$tools/apksigner" sign --ks "$work/key.p12" --ks-pass pass:fixture --min-sdk-version 35 \
    --v4-signing-enabled false --out "$out/processes.apk" "$work/unsigned.apk"
