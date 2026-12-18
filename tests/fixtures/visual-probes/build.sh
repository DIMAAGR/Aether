#!/bin/sh
# Produce six independent APKs using only Android SDK APIs. Isolation adds
# two arm64 JNI libraries and Media one, stored and 16 KiB aligned, loaded
# from the APK.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}
tools="$sdk/build-tools/36.1.0"
platform="$sdk/platforms/android-35/android.jar"
work=$(mktemp -d "${TMPDIR:-/tmp}/aether-visual.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
out="$here/build"
mkdir -p "$out"
ndk=$(ls -d "$sdk"/ndk/29.* | tail -1)
clang="$ndk/toolchains/llvm/prebuilt/darwin-x86_64/bin/clang"
for label in Hello Counter Input Layout Isolation Media; do
    probe=$(printf '%s' "$label" | tr '[:upper:]' '[:lower:]')
    stage="$work/$probe"
    mkdir -p "$stage/classes" "$stage/dex"
    sed -e "s/@PACKAGE@/dev.aether.probes.$probe/" -e "s/@LABEL@/$label Probe/" \
        -e "s/@ACTIVITY@/${label}Activity/" "$here/AndroidManifest.xml.in" > "$stage/AndroidManifest.xml"
    if [ "$label" = Isolation ] || [ "$label" = Media ]; then
        sed -i '' 's/<application /<application android:extractNativeLibs="false" /' "$stage/AndroidManifest.xml"
    fi
    "$tools/aapt2" link -I "$platform" --manifest "$stage/AndroidManifest.xml" \
        --min-sdk-version 35 --target-sdk-version 35 --version-code 1 --version-name 1.0 \
        -o "$stage/base.apk"
    javac --release 11 -cp "$platform" -d "$stage/classes" \
        "$here/src/dev/aether/visualprobes/${label}Activity.java"
    "$tools/d8" --release --min-api 35 --lib "$platform" --output "$stage/dex" \
        "$stage/classes/dev/aether/visualprobes/${label}Activity"*.class
    (
        cd "$stage/dex"
        touch -t 198001010000 classes.dex
        zip -q -X -D "$stage/base.apk" classes.dex
    )
    if [ "$label" = Isolation ]; then
        mkdir -p "$stage/native/lib/arm64-v8a"
        for name in isolation darwin; do
            "$clang" --target=aarch64-linux-android35 -shared -fPIC -O2 -Wall -Werror \
                -ffile-prefix-map="$here"=. -Wl,-z,max-page-size=16384 -Wl,--build-id=none -Wl,-s \
                -o "$stage/native/lib/arm64-v8a/libaether$name.so" "$here/jni/$name.c"
        done
        (
            cd "$stage/native"
            touch -t 198001010000 lib lib/arm64-v8a lib/arm64-v8a/*.so
            zip -q -X -D -0 "$stage/base.apk" lib/arm64-v8a/libaetherdarwin.so lib/arm64-v8a/libaetherisolation.so
        )
    fi
    if [ "$label" = Media ]; then
        mkdir -p "$stage/native/lib/arm64-v8a"
        "$clang" --target=aarch64-linux-android35 -shared -fPIC -O2 -Wall -Werror \
            -ffile-prefix-map="$here"=. -Wl,-z,max-page-size=16384 -Wl,--build-id=none -Wl,-s \
            -o "$stage/native/lib/arm64-v8a/libaethermedia.so" "$here/jni/media.c"
        (
            cd "$stage/native"
            touch -t 198001010000 lib lib/arm64-v8a lib/arm64-v8a/*.so
            zip -q -X -D -0 "$stage/base.apk" lib/arm64-v8a/libaethermedia.so
        )
    fi
    "$tools/zipalign" -f -P 16 4 "$stage/base.apk" "$out/$probe-unsigned.apk"
done
cd "$out"
shasum -a 256 ./*-unsigned.apk
if [ -f ../sha256.lock ]; then
    shasum -a 256 -c ../sha256.lock
fi
