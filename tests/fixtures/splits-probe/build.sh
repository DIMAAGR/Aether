#!/bin/sh
# Build and sign an app that comes in several APKs, and sets that must be
# refused. The keys are made for this build and thrown away.
#   splits/   the whole app: base, native code and one language
#   update/   the next version of the whole app
#   missing/  without the native code that the base requires
#   version/  with a language of another version of the app
#   signer/   with a language that somebody else signed
set -eu
here=$(cd "$(dirname "$0")" && pwd)
out=${1:?usage: build.sh OUTPUT_DIR}
. "$here/../ndk.sh"
tools="$sdk_root/build-tools/36.1.0"
platform="$sdk_root/platforms/android-35/android.jar"
work=$(mktemp -d "${TMPDIR:-/tmp}/aether-splits.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/classes" "$work/dex" "$work/gen" "$work/lib/arm64-v8a"
"$tools/aapt2" compile --dir "$here/res" -o "$work/res.zip"
base() { # name, language split, versionCode
    "$tools/aapt2" link -I "$platform" --manifest "$here/AndroidManifest.xml" --min-sdk-version 35 \
        --target-sdk-version 35 --version-code "$3" --version-name "1.$3" --java "$work/gen" \
        --split "$work/$2.first.apk:pt" -o "$work/$1.first.apk" "$work/res.zip"
}
base base pt 7
base newer newer_pt 8
javac --release 11 -Xlint:all,-options -Werror -cp "$platform" -d "$work/classes" \
    "$here"/src/org/example/splits/*.java "$work"/gen/org/example/splits/R.java
"$tools/d8" --release --min-api 35 --lib "$platform" --output "$work/dex" "$work"/classes/org/example/splits/*.class
touch -t 198001010000 "$work/dex/classes.dex" && chmod 644 "$work/dex/classes.dex"
for name in base newer; do (cd "$work/dex" && zip -q -X -D "$work/$name.first.apk" classes.dex); done
"$ndk_bin/clang" --target=aarch64-linux-android$API_LEVEL -O2 -fPIC -shared -Wall -Wextra -Werror \
    -Wl,-soname,libsplits.so -Wl,-z,max-page-size=16384 -Wl,--build-id=none \
    -o "$work/lib/arm64-v8a/libsplits.so" "$here/jni/splits.c"
touch -t 198001010000 "$work/lib/arm64-v8a/libsplits.so" && chmod 755 "$work/lib/arm64-v8a/libsplits.so"
link() { # name, split, type, versionCode
    sed -e "s/@SPLIT@/$2/" -e "s/@TYPES@/$3/" "$here/split.xml.in" >"$work/$1.xml"
    "$tools/aapt2" link -I "$platform" --manifest "$work/$1.xml" --version-code "$4" -o "$work/$1.first.apk"
}
link arm64 config.arm64_v8a base__abi 7
link newer_arm64 config.arm64_v8a base__abi 8
for name in arm64 newer_arm64; do (cd "$work" && zip -q -X -D -0 "$name.first.apk" lib/arm64-v8a/libsplits.so); done
for name in own stranger; do
    keytool -genkeypair -keystore "$work/$name.p12" -storetype PKCS12 -storepass fixture -alias fixture -keyalg EC \
        -validity 30 -dname "CN=Aether disposable $name fixture" >/dev/null 2>&1
done
sign() { # name, key, output
    [ -f "$work/$1.unsigned.apk" ] || "$tools/zipalign" -f -P 16 4 "$work/$1.first.apk" "$work/$1.unsigned.apk"
    mkdir -p "$(dirname "$out/$3")"
    "$tools/apksigner" sign --ks "$work/$2.p12" --ks-pass pass:fixture --min-sdk-version 35 \
        --v4-signing-enabled false --out "$out/$3" "$work/$1.unsigned.apk"
}
for set in splits missing version signer; do sign base own "$set/base.apk"; done
for set in splits version signer; do sign arm64 own "$set/config.arm64_v8a.apk"; done
sign pt own splits/config.pt.apk
sign pt own missing/config.pt.apk
sign newer_pt own version/config.pt.apk
sign newer own update/base.apk
sign newer_arm64 own update/config.arm64_v8a.apk
sign newer_pt own update/config.pt.apk
sign pt stranger signer/config.pt.apk
(cd "$work" && shasum -a 256 base.unsigned.apk arm64.unsigned.apk pt.unsigned.apk newer.unsigned.apk newer_arm64.unsigned.apk newer_pt.unsigned.apk | tee unsigned.sha256)
if [ -f "$here/sha256.lock" ]; then cmp "$work/unsigned.sha256" "$here/sha256.lock"; fi
