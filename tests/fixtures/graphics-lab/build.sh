#!/bin/sh
# Build and sign the Graphics Lab into the folder given. The key is made for
# this build and thrown away: nothing trusts it.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
out=${1:?usage: build.sh OUTPUT_DIR}
sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}
tools="$sdk/build-tools/36.1.0"
platform="$sdk/platforms/android-35/android.jar"
work=$(mktemp -d "${TMPDIR:-/tmp}/aether-lab.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir -p "$out" "$work/classes" "$work/dex"
"$tools/aapt2" link -I "$platform" --manifest "$here/AndroidManifest.xml" --min-sdk-version 30 \
    --target-sdk-version 35 --version-code 1 --version-name 1.0 -o "$work/base.apk"
javac --release 11 -Xlint:all,-options,-deprecation -Werror -cp "$platform" -d "$work/classes" "$here"/src/org/example/graphicslab/*.java
"$tools/d8" --release --min-api 30 --lib "$platform" --output "$work/dex" "$work"/classes/org/example/graphicslab/*.class
(cd "$work/dex" && touch -t 198001010000 classes.dex && chmod 644 classes.dex && zip -q -X -D "$work/base.apk" classes.dex)
"$tools/zipalign" -f -P 16 4 "$work/base.apk" "$work/unsigned.apk"
(cd "$work" && shasum -a 256 unsigned.apk | tee unsigned.sha256)
if [ -f "$here/sha256.lock" ]; then cmp "$work/unsigned.sha256" "$here/sha256.lock"; fi
keytool -genkeypair -keystore "$work/key.p12" -storetype PKCS12 -storepass fixture -alias fixture -keyalg EC \
    -validity 30 -dname "CN=Aether disposable Graphics Lab fixture" >/dev/null 2>&1
"$tools/apksigner" sign --ks "$work/key.p12" --ks-pass pass:fixture --min-sdk-version 30 \
    --v4-signing-enabled false --out "$out/graphics-lab.apk" "$work/unsigned.apk"
