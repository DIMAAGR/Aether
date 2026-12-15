#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."

sdk=${ANDROID_HOME:-"$HOME/Library/Android/sdk"}
image="$sdk/system-images/android-35/google_apis_ps16k/arm64-v8a/system.img"
expected=$(sed -n 's/^sha256_system.img=//p' tests/differential/reference.lock)
test -n "$expected"
test "$(shasum -a 256 "$image" | awk '{print $1}')" = "$expected"

debugfs=${AETHER_DEBUGFS:-/opt/homebrew/opt/e2fsprogs/sbin/debugfs}
work=target/m05-media
mkdir -p "$work"
scratch=$(mktemp -d "$work/scratch.XXXXXXXX")
trap 'rm -rf -- "$scratch"' EXIT

# The reference.lock digest identifies the layout. GPT super starts at
# sector 4096. Its single linear system extent starts at sector 2048
# within super and has 1741784 sectors of 512 bytes each.
dd if="$image" of="$scratch/system.ext4" bs=4096 skip=768 count=217723
catalog=src/subsystems/linux/arch/aarch64_darwin/art-images.tsv
while IFS= read -r guest; do
    name=${guest#/system/lib64/}
    case "$name" in ""|*/*|*[!a-zA-Z0-9_.-]*) exit 1 ;; esac
    digest=$(awk -v path="$guest" '$6 == path { print $1 }' "$catalog")
    test -n "$digest"
    "$debugfs" -R "dump $guest $scratch/$name" "$scratch/system.ext4"
    printf '%s  %s\n' "$digest" "$scratch/$name" | shasum -a 256 -c -
    if [ -e "$work/$name" ]; then
        cmp "$scratch/$name" "$work/$name"
    else
        ln "$scratch/$name" "$work/$name"
    fi
done < tests/differential/media-jni.lock
