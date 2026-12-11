#!/bin/sh
set -eu
cd "$(dirname "$0")/../../.."
. tests/fixtures/ndk.sh

work=target/differential/aet-030-input-upstream
native=target/differential/aet-029/upstream/frameworks-native
core=target/differential/aet-029/upstream/system-core
logging=target/differential/aet-029/upstream/system-logging
base=target/differential/art/high-heap/aosp/libbase-pin.tar.gz
libcxx=target/differential/bionic/files/system/lib64/libc++.so
reader="$work/reader-projection/system/lib64/libinputreader.so"

test "$(git -C "$native" rev-parse HEAD)" = f7274fca5e36082674740bc6c976f73c4578d009
test "$(git -C "$core" rev-parse HEAD)" = fc7bc8c4bfb4c6095e34ea784509dae56f25b486
test "$(git -C "$logging" rev-parse HEAD)" = 54d3fa266d2123c0b076c646fae60d049311052a
for checkout in "$native" "$core" "$logging"; do
    test -z "$(git -C "$checkout" status --porcelain --untracked-files=no)"
done
base_pin=$(awk '$1 == "libbase" { print $4 }' tests/fixtures/dex-probe/art_high_heap/sources.lock)
reader_pin=$(awk '$2 == "/system/lib64/libinputreader.so" { print $3; exit }' tests/differential/eventhub-native.lock)
printf '%s  %s\n' "$base_pin" "$base" "$reader_pin" "$reader" \
    794eb8fafd7be35da3725e9ec0b15189c6f4f2544f5b78afd8a647dde5b69195 "$libcxx" | shasum -a 256 -c

mkdir -p "$work/include/fmt" "$work/aidl-gen" "$work/platform-libcxx"
base_headers=$(mktemp -d "$work/libbase.XXXXXXXX")
trap 'rm -rf "$base_headers"' EXIT
tar -xzf "$base" -C "$base_headers"
sed 's/^#define _LIBCPP_ABI_NAMESPACE __ndk1$/#define _LIBCPP_ABI_NAMESPACE __1/' \
    "$ndk/toolchains/llvm/prebuilt/darwin-x86_64/sysroot/usr/include/c++/v1/__config_site" \
    > "$work/platform-libcxx/__config_site"

while read -r digest name; do
    file="$work/include/fmt/$name"
    if [ ! -s "$file" ]; then
        curl -fsSL --max-time 30 "https://android.googlesource.com/platform/external/fmtlib/+/android-15.0.0_r1/include/fmt/$name?format=TEXT" \
            -o "$file.b64"
        base64 -D -i "$file.b64" -o "$file"
    fi
    printf '%s  %s\n' "$digest" "$file" | shasum -a 256 -c
done < tests/fixtures/system-server/eventhub-headers.lock

input="$native/libs/input"
for name in IInputConstants PointerIconType; do
    "$sdk_root/build-tools/35.0.0/aidl" --lang=cpp -I "$input" \
        -h "$work/include" -o "$work/aidl-gen" "$input/android/os/$name.aidl"
done
"$ndk_bin/clang++" --target=aarch64-linux-android35 -std=c++20 -O2 -fPIE -fno-rtti -fno-exceptions \
    -ffixed-x18 -I"$work/platform-libcxx" -I"$work/include" -I"$native/include" \
    -I"$native/services/inputflinger/reader/include" -I"$native/services/inputflinger/include" \
    -I"$native/services/batteryservice/include" -I"$native/libs/ftl/include" -I"$native/libs/ui/include" \
    -I"$native/libs/math/include" -I"$native/libs/nativebase/include" -I"$native/libs/nativewindow/include" \
    -I"$base_headers/include" -I"$native/libs/binder/include" -I"$core/libcutils/include" \
    -I"$core/libsystem/include" -I"$core/libutils/include" -I"$core/libutils/binder/include" \
    -I"$logging/liblog/include" -I"$native/libs/arect/include" \
    -c tests/fixtures/system-server/eventhub_probe.cpp -o "$work/eventhub_probe.o"
"$ndk_bin/clang++" --target=aarch64-linux-android35 -nostdlib++ -pie -Wl,-z,now,-z,max-page-size=16384,--build-id=sha1 \
    "$work/eventhub_probe.o" "$reader" "$libcxx" -o "$work/eventhub-probe"
shasum -a 256 "$work/eventhub-probe"
