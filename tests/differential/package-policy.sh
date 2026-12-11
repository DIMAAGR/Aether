#!/bin/sh
# Sources and offsets belong to the GPT/liblp layout in reference.lock.
set -eu
cd "$(dirname "$0")/../.."
out=${1:?framework assets directory}
image=${ANDROID_HOME:-$HOME/Library/Android/sdk}/system-images/android-35/google_apis_ps16k/arm64-v8a/system.img
expected=$(sed -n 's/^sha256_system.img=//p' tests/differential/reference.lock)
test "$(shasum -a 256 "$image" | cut -d ' ' -f1)" = "$expected"
e2=${AETHER_E2FSPROGS:-/opt/homebrew/opt/e2fsprogs}
scratch=$(mktemp -d "$out/mac-policy.XXXXXXXX")
trap 'rm -rf "$scratch"' EXIT
cc -O2 -Wall -Wextra -Werror -I"$e2/include" tests/fixtures/system-server/read_policy_image.c \
    "$e2/lib/libext2fs.2.1.dylib" -Wl,-needed_library,"$e2/lib/libcom_err.1.1.dylib" -o "$scratch/read"
while read -r sector source name context hash; do
    "$scratch/read" "$image" "offset=$((512*(4096+sector)))" "$source" "u:object_r:$context:s0" > "$scratch/$name"
    printf '%s  %s\n' "$hash" "$scratch/$name" | shasum -a 256 -c
    mv "$scratch/$name" "$out/$name"
done <<'POLICIES'
2048 /system/etc/selinux/plat_mac_permissions.xml plat_mac_permissions.xml mac_perms_file 2fd5ca8e7157079fed9bd3595c83918c71017edfb8d08d765727e86fead78bc3
1759232 /etc/selinux/system_ext_mac_permissions.xml system_ext_mac_permissions.xml mac_perms_file 9fc6e3bc49b67055ec3e2059f5fce7c7e5b72069697d82f963aec4dd2d61fcf0
2048 /system/etc/selinux/plat_file_contexts plat_file_contexts file_contexts_file dfba7e39eae2737ab051638b2220cb68509d6d51cc0c8e7079303da5e4a54555
1759232 /etc/selinux/system_ext_file_contexts system_ext_file_contexts file_contexts_file e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
6647808 /etc/selinux/vendor_file_contexts vendor_file_contexts vendor_configs_file df705da6b4a021fd3e7c12d1c2fc27230a70ec12270a17a8375ee701b80065db
6647808 /etc/selinux/vendor_mac_permissions.xml vendor_mac_permissions.xml vendor_configs_file 5dd587b84d7db230355c039d84f381367af4338725a21e9a7c71c2baeb582c44
POLICIES
