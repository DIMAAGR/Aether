#!/bin/sh
# Build and sign the app that asks for a Google account, into the folder given.
# Its key is made for this build and thrown away, so Google never knows it.
# It says only whether a name and a token came, never what they are.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
out=${1:?usage: build.sh OUTPUT_DIR}
sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}
tools="$sdk/build-tools/36.1.0"
platform="$sdk/platforms/android-35/android.jar"
work=$(mktemp -d "${TMPDIR:-/tmp}/aether-google-account.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir -p "$out" "$work/classes" "$work/dex"
javac --release 11 -Xlint:all,-options,-deprecation -Werror -cp "$platform" -d "$work/classes" "$here"/src/org/example/googleaccount/*.java
"$tools/d8" --release --min-api 35 --lib "$platform" --output "$work/dex" "$work"/classes/org/example/googleaccount/*.class
touch -t 198001010000 "$work/dex/classes.dex" && chmod 644 "$work/dex/classes.dex"
"$tools/aapt2" link -I "$platform" --manifest "$here/AndroidManifest.xml" --min-sdk-version 35 --target-sdk-version 35 \
    --version-code 1 --version-name 1.0 -o "$work/base.apk"
(cd "$work/dex" && zip -q -X -D "$work/base.apk" classes.dex)
"$tools/zipalign" -f -P 16 4 "$work/base.apk" "$work/google.unsigned.apk"
keytool -genkeypair -keystore "$work/key.p12" -storetype PKCS12 -storepass fixture -alias fixture -keyalg EC \
    -validity 30 -dname "CN=Aether disposable Google account fixture" >/dev/null 2>&1
"$tools/apksigner" sign --ks "$work/key.p12" --ks-pass pass:fixture --min-sdk-version 35 \
    --v4-signing-enabled false --out "$out/google.apk" "$work/google.unsigned.apk"
(cd "$work" && shasum -a 256 google.unsigned.apk | tee unsigned.sha256)
if [ -f "$here/sha256.lock" ]; then cmp "$work/unsigned.sha256" "$here/sha256.lock"; fi
