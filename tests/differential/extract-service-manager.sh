#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."

sdk=${ANDROID_HOME:-"$HOME/Library/Android/sdk"}
image="$sdk/system-images/android-35/google_apis_ps16k/arm64-v8a/system.img"
expected=$(sed -n 's/^sha256_system.img=//p' tests/differential/reference.lock)
test -n "$expected"
test "$(shasum -a 256 "$image" | awk '{print $1}')" = "$expected"

debugfs=${AETHER_DEBUGFS:-/opt/homebrew/opt/e2fsprogs/sbin/debugfs}
work=target/differential/aet-029/uapi/service-manager
mkdir -p "$work"
scratch=$(mktemp -d "$work/scratch.XXXXXXXX")
trap 'rm -rf -- "$scratch"' EXIT

# The reference.lock digest identifies the layout. GPT super starts at
# sector 4096. Its single linear system extent starts at sector 2048
# within super and has 1741784 sectors of 512 bytes each.
dd if="$image" of="$scratch/system.ext4" bs=4096 skip=768 count=217723
dump() {
    "$debugfs" -R "dump $1 $scratch/$2" "$scratch/system.ext4"
    test "$(shasum -a 256 "$scratch/$2" | awk '{ print $1 }')" = "$3"
}
dump /system/bin/servicemanager servicemanager bb2d2848b381240ea26da09109d09026565e685a89b7abdbf168f3661bdbe46f
dump /system/bin/bootstrap/linker64 linker64 3a3e519893aa23a5d311e6032a57cec875d47cc9071553b2358a46e6f66686db
dump /system/lib64/libvintf.so libvintf.so d212fa25df59ac0bdae57d720f52d7195765bcb343a27d19fbe42cf2b9151abd
dump /system/lib64/libtinyxml2.so libtinyxml2.so 758318a0fda5252a92a705897214a3864fdd60089a4f6bbdfa83e209fa777da3
mv "$scratch/servicemanager" "$scratch/linker64" "$scratch/libvintf.so" "$scratch/libtinyxml2.so" "$work/"
