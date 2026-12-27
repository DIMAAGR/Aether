#!/bin/sh
# Build and sign the account APKs into the folder given. Each has its own key,
# made for this build and thrown away: nothing trusts them, and so the others
# are strangers to the owner.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
out=${1:?usage: build.sh OUTPUT_DIR}
sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}
tools="$sdk/build-tools/36.1.0"
platform="$sdk/platforms/android-35/android.jar"
work=$(mktemp -d "${TMPDIR:-/tmp}/aether-accounts.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir -p "$out" "$work/classes" "$work/dex"
"$tools/aapt2" compile --dir "$here/res" -o "$work/res.zip"
javac --release 11 -Xlint:all,-options,-deprecation -Werror -cp "$platform" -d "$work/classes" "$here"/src/org/example/accounts/*.java
"$tools/d8" --release --min-api 35 --lib "$platform" --output "$work/dex" "$work"/classes/org/example/accounts/*.class
touch -t 198001010000 "$work/dex/classes.dex" && chmod 644 "$work/dex/classes.dex"
package() { # name, manifest, compiled resources
    "$tools/aapt2" link -I "$platform" --manifest "$2" --min-sdk-version 35 --target-sdk-version 35 \
        --version-code 1 --version-name 1.0 -o "$work/$1.base.apk" ${3:+"$3"}
    (cd "$work/dex" && zip -q -X -D "$work/$1.base.apk" classes.dex)
    "$tools/zipalign" -f -P 16 4 "$work/$1.base.apk" "$work/$1.unsigned.apk"
    keytool -genkeypair -keystore "$work/$1.p12" -storetype PKCS12 -storepass fixture -alias fixture -keyalg EC \
        -validity 30 -dname "CN=Aether disposable Accounts fixture" >/dev/null 2>&1
    "$tools/apksigner" sign --ks "$work/$1.p12" --ks-pass pass:fixture --min-sdk-version 35 \
        --v4-signing-enabled false --out "$out/$1.apk" "$work/$1.unsigned.apk"
}
package accounts "$here/AndroidManifest.xml" "$work/res.zip"
package viewer "$here/viewer/AndroidManifest.xml"
package chooser "$here/chooser/AndroidManifest.xml"
(cd "$work" && shasum -a 256 accounts.unsigned.apk viewer.unsigned.apk chooser.unsigned.apk | tee unsigned.sha256)
if [ -f "$here/sha256.lock" ]; then cmp "$work/unsigned.sha256" "$here/sha256.lock"; fi
