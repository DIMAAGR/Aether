#!/bin/sh
# Build and sign the WebView of a session into the folder given. The key is
# made for this build and thrown away: the session trusts the digest of the
# code, pinned in ../provider.rs, and not who signed it.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
out=${1:?usage: build.sh OUTPUT_DIR}
. "$here/../../../../../tests/fixtures/java-toolchain.sh"
work=$(mktemp -d "${TMPDIR:-/tmp}/aether-webview.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir -p "$out" "$work/stubs" "$work/classes" "$work/dex"
"$javac" --release 11 -cp "$android_jar" -d "$work/stubs" "$here"/stubs/android/webkit/*.java
"$javac" --release 11 -Xlint:all,-options,-deprecation,-removal,-serial,-classfile -Werror \
    -cp "$work/stubs:$android_jar" -d "$work/classes" $(find "$here/java" -name '*.java' | LC_ALL=C sort)
"$d8" --release --min-api 35 --lib "$android_jar" --classpath "$work/stubs" --output "$work/dex" \
    $(find "$work/classes" -name '*.class' | LC_ALL=C sort)
touch -t 198001010000 "$work/dex/classes.dex" && chmod 644 "$work/dex/classes.dex"
# Apps read the version of the engine here. It is the one that the user agent
# names, in Factory.java, and the code is the same number.
"$build_tools/aapt2" link -I "$android_jar" --manifest "$here/AndroidManifest.xml" --min-sdk-version 35 \
    --target-sdk-version 35 --version-code 605001015 --version-name 605.1.15 -o "$work/base.apk"
(cd "$work/dex" && zip -q -X -D "$work/base.apk" classes.dex)
"$build_tools/zipalign" -f -P 16 4 "$work/base.apk" "$work/unsigned.apk"
"$java_home/bin/keytool" -genkeypair -keystore "$work/key.p12" -storetype PKCS12 -storepass fixture -alias fixture \
    -keyalg EC -validity 30 -dname "CN=Aether WebView build" >/dev/null 2>&1
"$build_tools/apksigner" sign --ks "$work/key.p12" --ks-pass pass:fixture --min-sdk-version 35 \
    --v4-signing-enabled false --out "$out/aether-webview.apk" "$work/unsigned.apk"
shasum -a 256 "$work/dex/classes.dex" | cut -d' ' -f1
