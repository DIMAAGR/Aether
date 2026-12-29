#!/bin/sh
# Supply a new output directory. Nothing is installed or launched.
set -eu
umask 077
here=$(cd "$(dirname "$0")" && pwd)
out=${1:?usage: sh build.sh NEW_OUTPUT_DIRECTORY}
sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}
tools="$sdk/build-tools/36.1.0"
platform="$sdk/platforms/android-35/android.jar"
llvm="$sdk/ndk/29.0.14033849/toolchains/llvm/prebuilt/darwin-x86_64/bin"
mkdir "$out"
out=$(cd "$out" && pwd)
stage=$(mktemp -d "$out/work.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
cd "$stage"
mkdir -p classes lib/arm64-v8a
export HOME="$stage"
"$llvm/clang" --target=aarch64-linux-android35 -shared -fPIC -O2 -Wall -Wextra -Werror \
  -ffile-prefix-map="$here"=. -Wl,-z,max-page-size=16384 -Wl,--build-id=none -Wl,-s \
  -o lib/arm64-v8a/libnetlinktrunc.so "$here/probe.c"
"$llvm/llvm-readelf" -lW lib/arm64-v8a/libnetlinktrunc.so
javac --release 11 -cp "$platform" -d classes "$here/ProbeActivity.java"
"$tools/d8" --release --min-api 35 --lib "$platform" --output . classes/dev/aether/netlinktrunc/*.class
"$tools/aapt2" link -I "$platform" --manifest "$here/AndroidManifest.xml" \
  --min-sdk-version 35 --target-sdk-version 35 --version-code 1 --version-name 1.0 -o base.apk
touch -t 198001010000 classes.dex lib/arm64-v8a/libnetlinktrunc.so
zip -q -X -D base.apk classes.dex
zip -q -X -D -0 base.apk lib/arm64-v8a/libnetlinktrunc.so
"$tools/zipalign" -P 16 4 base.apk aligned.apk
keytool -genkeypair -keystore signing.p12 -storetype PKCS12 -storepass fixture -alias fixture \
  -keyalg EC -validity 30 -dname "CN=Disposable Netlink Truncation fixture"
"$tools/apksigner" sign --ks signing.p12 --ks-pass pass:fixture --min-sdk-version 35 \
  --v4-signing-enabled false --out "$out/netlink-trunc.apk" aligned.apk
cd "$out"
"$tools/apksigner" verify netlink-trunc.apk
"$tools/zipalign" -c -P 16 4 netlink-trunc.apk
shasum -a 256 netlink-trunc.apk
