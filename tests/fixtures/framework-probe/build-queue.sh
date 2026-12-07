#!/bin/sh
set -eu
cd "$(dirname "$0")/../../.."
. tests/fixtures/ndk.sh

work=target/differential/framework-probe
upstream="$work/upstream"
headers=target/differential/aet-029/upstream
base_archive=target/differential/art/high-heap/aosp/libbase-pin.tar.gz
inputs=target/differential/art/high-heap-apex/files
mkdir -p "$upstream/include/nativehelper"

fetch() {
    repository=$1
    source_file=$2
    output="$upstream/$3"
    digest=$4
    if [ ! -s "$output" ]; then
        curl -fsSL "https://android.googlesource.com/platform/$repository/+/android-15.0.0_r1/$source_file?format=TEXT" > "$output.b64"
        base64 -D -i "$output.b64" -o "$output"
    fi
    test "$(shasum -a 256 "$output" | cut -d ' ' -f 1)" = "$digest"
}

fetch frameworks/base core/jni/android_os_MessageQueue.cpp android_os_MessageQueue.cpp 674cf31cc260d17a1d1ee302f1817dad7cd98211cac3d8608546d498da0ff092
fetch frameworks/base core/jni/android_os_MessageQueue.h android_os_MessageQueue.h 64d3ba4847e7ea6b82bacd6d626e3e920e540c1026bcae6da10858f1efb89ce1
fetch frameworks/base core/jni/jni_wrappers.h jni_wrappers.h d5bde485332cec5df45d31d86917b3edeb4af6195f4c0ed6cf229b873cdb4002
fetch libnativehelper include/nativehelper/JNIHelp.h include/nativehelper/JNIHelp.h 610f4efca3586ffc3af31360789b5702d71533dab085771d94ae6be857493940

test "$(git -C "$headers/system-core" rev-parse HEAD)" = fc7bc8c4bfb4c6095e34ea784509dae56f25b486
test "$(git -C "$headers/system-logging" rev-parse HEAD)" = 54d3fa266d2123c0b076c646fae60d049311052a
for checkout in system-core system-logging; do
    test -z "$(git -C "$headers/$checkout" status --porcelain --untracked-files=no)"
done
base_digest=$(awk '$1 == "libbase" { print $4 }' tests/fixtures/dex-probe/art_high_heap/sources.lock)
test "$(shasum -a 256 "$base_archive" | cut -d ' ' -f 1)" = "$base_digest"
for library in /system/lib64/libutils.so /system/lib64/liblog.so /system/lib64/libc++.so \
               /apex/com.android.art/lib64/libnativehelper.so; do
    expected=$(awk -v file="$library" '$2 == file { print $1 }' tests/differential/art.lock)
    test "$(shasum -a 256 "$inputs$library" | cut -d ' ' -f 1)" = "$expected"
done

base=$(mktemp -d "$work/libbase.XXXXXXXX")
trap 'rm -rf "$base"' EXIT
tar -xzf "$base_archive" -C "$base"
git -C "$headers/system-core" archive --format=tar HEAD libsystem/include/system > "$base/libsystem.tar"
tar -xf "$base/libsystem.tar" -C "$base"

# The implementation uses the original wrappers with all fatal checks.
# Remove umbrella headers whose other services are not needed by this file.
sed -e '/^#include <android_runtime\/AndroidRuntime.h>/d' \
    -e 's/^#include "core_jni_helpers.h"/#include "jni_wrappers.h"/' \
    "$upstream/android_os_MessageQueue.cpp" > "$work/message_queue.cpp"

mkdir -p "$work/platform-libcxx"
sed 's/^#define _LIBCPP_ABI_NAMESPACE __ndk1$/#define _LIBCPP_ABI_NAMESPACE __1/' \
    "$ndk/toolchains/llvm/prebuilt/darwin-x86_64/sysroot/usr/include/c++/v1/__config_site" \
    > "$work/platform-libcxx/__config_site"

"$ndk_bin/clang++" --target=aarch64-linux-android35 -std=c++20 -O2 -fPIC -shared \
    -ffixed-x18 -fno-rtti -fno-exceptions -nostdlib++ -D__ANDROID_VNDK__ \
    -I"$work/platform-libcxx" -I"$upstream" -I"$upstream/include" \
    -I"$headers/system-core/libutils/include" -I"$headers/system-core/libutils/binder/include" \
    -I"$headers/system-core/libcutils/include" -I"$headers/system-logging/liblog/include" \
    -I"$base/include" -I"$base/libsystem/include" \
    -Wl,-z,defs,-z,now,-z,max-page-size=16384,--build-id=sha1 \
    -Wl,-soname,libaether_framework_queue.so \
    "$work/message_queue.cpp" tests/fixtures/framework-probe/register_queue.cpp \
    "$inputs/system/lib64/libutils.so" "$inputs/system/lib64/liblog.so" \
    "$inputs/system/lib64/libc++.so" "$inputs/apex/com.android.art/lib64/libnativehelper.so" \
    -o "$work/libaether_framework_queue.so"
shasum -a 256 "$work/libaether_framework_queue.so"
