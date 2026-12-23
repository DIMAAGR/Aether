#!/bin/sh
# Build three probes into the folder given: the callee, a caller signed with
# another key, and the same caller signed with the key of the callee. The keys
# are made for this build and thrown away: nothing trusts them.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
out=${1:?usage: build.sh OUTPUT_DIR}
sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}
tools="$sdk/build-tools/36.1.0"
platform="$sdk/platforms/android-35/android.jar"
work=$(mktemp -d "${TMPDIR:-/tmp}/aether-neighbors.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir -p "$out"
for key in one two; do
    keytool -genkeypair -keystore "$work/$key.p12" -storetype PKCS12 -storepass fixture -alias fixture \
        -keyalg EC -validity 30 -dname "CN=Aether disposable Neighbors fixture $key" >/dev/null 2>&1
done
probe() { # NAME SOURCE PACKAGE KEY
    mkdir -p "$work/$1/classes" "$work/$1/dex"
    "$tools/aapt2" link -I "$platform" --manifest "$here/$2/AndroidManifest.xml" --min-sdk-version 35 \
        --target-sdk-version 35 --version-code 1 --version-name 1.0 --rename-manifest-package "$3" \
        -o "$work/$1/base.apk"
    javac --release 11 -cp "$platform" -d "$work/$1/classes" "$here/$2"/src/org/example/"$2"/*.java
    "$tools/d8" --release --min-api 35 --lib "$platform" --output "$work/$1/dex" \
        "$work/$1"/classes/org/example/"$2"/*.class
    (cd "$work/$1/dex" && touch -t 198001010000 classes.dex && chmod 644 classes.dex \
        && zip -q -X -D "$work/$1/base.apk" classes.dex)
    "$tools/zipalign" -f -P 16 4 "$work/$1/base.apk" "$work/$1.unsigned.apk"
    "$tools/apksigner" sign --ks "$work/$4.p12" --ks-pass pass:fixture --min-sdk-version 35 \
        --v4-signing-enabled false --out "$out/$1.apk" "$work/$1.unsigned.apk"
}
probe callee callee org.example.callee one
probe caller caller org.example.caller two
probe sibling caller org.example.sibling one
(cd "$work" && shasum -a 256 ./*.unsigned.apk | tee unsigned.sha256)
if [ -f "$here/sha256.lock" ]; then cmp "$work/unsigned.sha256" "$here/sha256.lock"; fi
