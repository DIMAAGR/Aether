#!/bin/sh
set -eu
cd "$(dirname "$0")/../../.."
. tests/fixtures/ndk.sh

work=target/differential/aet-030/apex-service
source="$work/aidl/android/apex"
upstream=https://android.googlesource.com/platform/system/apex/+/refs/tags/android-15.0.0_r1/apexd/aidl/android/apex
native=target/differential/aet-029/upstream/frameworks-native
test "$(git -C "$native" rev-parse HEAD)" = f7274fca5e36082674740bc6c976f73c4578d009
test -z "$(git -C "$native" status --porcelain --untracked-files=all -- libs/binder/ndk)"
binder="$native/libs/binder/ndk"
mkdir -p "$source" "$work/gen" "$work/include"
while read -r digest name; do
    if [ ! -f "$source/$name" ]; then
        curl -fsSL --max-time 30 "$upstream/$name?format=TEXT" -o "$source/$name.b64"
        base64 -D -i "$source/$name.b64" -o "$source/$name"
    fi
    printf '%s  %s\n' "$digest" "$source/$name" | shasum -a 256 -c
done < tests/fixtures/system-server/apex-aidl.lock

"$sdk_root/build-tools/35.0.0/aidl" --lang=ndk -I "$work/aidl" \
    -o "$work/gen" -h "$work/include" "$source"/*.aidl
for program in apex-query apex-service; do
    source_file="tests/fixtures/system-server/$(printf '%s' "$program" | tr '-' '_').cpp"
    "$ndk_bin/clang++" --target=aarch64-linux-android35 -std=c++20 -O2 -fPIE -pie -static-libstdc++ \
        -Wall -Wextra -Werror -Wl,-z,now,-z,max-page-size=16384,--build-id=sha1 \
        -I "$work/include" -isystem "$binder/include_cpp" \
        "$source_file" "$work/gen"/android/apex/*.cpp -lbinder_ndk -o "$work/$program"
    shasum -a 256 "$work/$program"
done
