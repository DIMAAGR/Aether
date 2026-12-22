#!/bin/sh
# The boot class path module that only apps need, from the pinned image.
set -eu
cd "$(dirname "$0")/../.."
sdk=${ANDROID_HOME:-"$HOME/Library/Android/sdk"}
image="$sdk/system-images/android-35/google_apis_ps16k/arm64-v8a/system.img"
expected=$(sed -n 's/^sha256_system.img=//p' tests/differential/reference.lock)
test -n "$expected"
test "$(shasum -a 256 "$image" | awk '{print $1}')" = "$expected"
debugfs=${AETHER_DEBUGFS:-/opt/homebrew/opt/e2fsprogs/sbin/debugfs}
work=target/m07-modules
mkdir -p "$work"
scratch=$(mktemp -d "$work/scratch.XXXXXXXX")
trap 'rm -rf -- "$scratch"' EXIT
# The system extent starts at 4096 sectors of super plus 2048 (see
# extract-media-jni.sh). debugfs reads it in place, without a copy.
"$debugfs" -R "dump /system/apex/com.google.android.sdkext.apex $scratch/sdkext.apex" "$image?offset=3145728"
unzip -q "$scratch/sdkext.apex" apex_payload.img -d "$scratch"
read -r digest guest < tests/differential/app-sdkext.lock
name=${guest##*/}
"$debugfs" -R "dump /javalib/$name $scratch/$name" "$scratch/apex_payload.img"
printf '%s  %s\n' "$digest" "$scratch/$name" | shasum -a 256 -c -
chmod 444 "$scratch/$name"
mv -f "$scratch/$name" "$work/$name"
