#!/bin/sh
# Original libraries, of the NDK and of the framework, that no framework closure already projects (AET-183).
set -eu
cd "$(dirname "$0")/../.."

sdk=${ANDROID_HOME:-"$HOME/Library/Android/sdk"}
image="$sdk/system-images/android-35/google_apis_ps16k/arm64-v8a/system.img"
debugfs=${AETHER_DEBUGFS:-/opt/homebrew/opt/e2fsprogs/sbin/debugfs}
work=target/m05-ndk
mkdir -p "$work"
scratch=$(mktemp -d "$work/scratch.XXXXXXXX")
trap 'rm -rf -- "$scratch"' EXIT

# GPT super starts at sector 4096 and its linear system extent at sector 2048
# within it (extract-media-jni.sh). Read in place. The catalog pins each file.
catalog=src/subsystems/linux/arch/aarch64_darwin/art-images.tsv
while IFS= read -r guest; do
    name=${guest#/system/lib64/}
    case "$name" in ""|*/*|*[!a-zA-Z0-9_.+-]*) exit 1 ;; esac
    digest=$(awk -v path="$guest" '$6 == path { print $1 }' "$catalog")
    test -n "$digest"
    "$debugfs" -R "dump $guest $scratch/$name" "$image?offset=3145728"
    printf '%s  %s\n' "$digest" "$scratch/$name" | shasum -a 256 -c -
    mv -f "$scratch/$name" "$work/$name"
done < tests/differential/ndk-libraries.lock
