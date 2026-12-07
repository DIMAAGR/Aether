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
mode=${1:-queue}
case "$mode" in queue|assets) ;; *) exit 2 ;; esac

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

if [ "$mode" = assets ]; then
    mkdir -p "$upstream/include_platform/nativehelper" "$upstream/header_only_include/nativehelper" \
        "$upstream/include/util"
    fetch frameworks/base core/jni/android_content_res_ApkAssets.cpp android_content_res_ApkAssets.cpp 07b1fd4ef11d142254661ec9fe442212372f6af940753e644049163f2d8e5bf9
    fetch frameworks/base core/jni/android_content_res_ApkAssets.h android_content_res_ApkAssets.h b91f6796b7c4d2f0fb48459c0712d2fc11631ddab32d639cc4c8eda57cc02ef8
    fetch frameworks/base core/jni/android_util_StringBlock.cpp android_util_StringBlock.cpp 43f90676bae3258fab90745aadd6f508346a0653a00d21b1ad06db5bcbff57fa
    fetch libnativehelper include/nativehelper/ScopedUtfChars.h include/nativehelper/ScopedUtfChars.h 4765dc3a995d92ecc8111ab54d86a0fdd8f513e5450e2ff8ea93e3244537b292
    fetch libnativehelper include_platform/nativehelper/JNIPlatformHelp.h include_platform/nativehelper/JNIPlatformHelp.h 57ef3faa2a46d68ec7059d62d62fa4929f8884458f9e1b8889c01c60abba1c25
    fetch libnativehelper header_only_include/nativehelper/scoped_utf_chars.h header_only_include/nativehelper/scoped_utf_chars.h 14b61cedec183ed2da45bd44ddd186885916be9329e9fbbae6feff356b67a779
    fetch libnativehelper header_only_include/nativehelper/nativehelper_utils.h header_only_include/nativehelper/nativehelper_utils.h e216014aef0ba4c7c889009a75e2fbcbcc33cc6ba8c2e98af42021d51da9dc8d
    fetch system/incremental_delivery incfs/util/include/util/map_ptr.h include/util/map_ptr.h f67c6e7624dda4f48d493c3dafd3751359d0e8575016e2b92b652ce1882116e2
    archive="$upstream/androidfw-headers.tar.gz"
    if [ ! -s "$archive" ]; then
        curl -fsSL "https://android.googlesource.com/platform/frameworks/base/+archive/android-15.0.0_r1/libs/androidfw/include/androidfw.tar.gz" -o "$archive"
    fi
    test "$(shasum -a 256 "$archive" | cut -d ' ' -f 1)" = 221e13899129c1d7e99e2149cdadfec06b7675320e863006a717673146fa31da
    mkdir -p "$base/androidfw"
    tar -xzf "$archive" -C "$base/androidfw"
    archive="$upstream/fmt-headers.tar.gz"
    if [ ! -s "$archive" ]; then
        curl -fsSL "https://android.googlesource.com/platform/external/fmtlib/+archive/android-15.0.0_r1/include/fmt.tar.gz" -o "$archive"
    fi
    test "$(shasum -a 256 "$archive" | cut -d ' ' -f 1)" = 6ebe768d5cbf9e2cb60f2d8f408a55c796754f81fbb2b56177a4fd90af6ec664
    mkdir -p "$base/fmt"
    tar -xzf "$archive" -C "$base/fmt"
    sed -e 's|^#include "core_jni_helpers.h"|#include "register_assets.h"\n#include "jni_wrappers.h"\n#include <nativehelper/JNIPlatformHelp.h>|' \
        -e 's/AndroidRuntime::getJNIEnv()/android::frameworkEnv()/g' \
        "$upstream/android_content_res_ApkAssets.cpp" > "$work/apk_assets.cpp"
    sed 's|^#include <core_jni_helpers.h>|#include "jni_wrappers.h"|' \
        "$upstream/android_util_StringBlock.cpp" > "$work/string_block.cpp"
    asset_libs=${2:?path to the staged framework libraries}
    test "$(shasum -a 256 "$asset_libs/libandroidfw.so" | cut -d ' ' -f 1)" = 531aeb9ca7669816dff2d93cb31e3fe1051d3d844b3bc7a389358549ff49bced
    for dependency in libbase.so libcutils.so; do
        file="/system/lib64/$dependency"
        pin=$(awk -v file="$file" '$2 == file { print $1 }' tests/differential/art.lock)
        test "$(shasum -a 256 "$inputs$file" | cut -d ' ' -f 1)" = "$pin"
    done
    library=libaether_framework_assets.so
    set -- "$work/apk_assets.cpp" "$work/string_block.cpp" tests/fixtures/framework-probe/register_assets.cpp \
        -DFMT_HEADER_ONLY -I"$base" -I"$upstream/include_platform" -I"$upstream/header_only_include" \
        -Itests/fixtures/framework-probe "$asset_libs/libandroidfw.so" \
        "$inputs/system/lib64/libbase.so" "$inputs/system/lib64/libcutils.so"
else
    library=libaether_framework_queue.so
    set -- "$work/message_queue.cpp" tests/fixtures/framework-probe/register_queue.cpp
fi

"$ndk_bin/clang++" --target=aarch64-linux-android35 -std=c++20 -O2 -fPIC -shared \
    -ffixed-x18 -fno-rtti -fno-exceptions -nostdlib++ -D__ANDROID_VNDK__ \
    -I"$work/platform-libcxx" -I"$upstream" -I"$upstream/include" \
    -I"$headers/system-core/libutils/include" -I"$headers/system-core/libutils/binder/include" \
    -I"$headers/system-core/libcutils/include" -I"$headers/system-logging/liblog/include" \
    -I"$base/include" -I"$base/libsystem/include" \
    -Wl,-z,defs,-z,now,-z,max-page-size=16384,--build-id=sha1 \
    -Wl,-soname,"$library" "$@" \
    "$inputs/system/lib64/libutils.so" "$inputs/system/lib64/liblog.so" \
    "$inputs/system/lib64/libc++.so" "$inputs/apex/com.android.art/lib64/libnativehelper.so" \
    -o "$work/$library"
shasum -a 256 "$work/$library"

if [ "$mode" = assets ]; then
    "$ndk_bin/clang" --target=aarch64-linux-android35 -O2 -fPIC -shared \
        -ffixed-x18 -Wall -Wextra -Werror \
        -Wl,-z,defs,-z,now,-z,max-page-size=16384,--build-id=sha1 -Wl,-soname,libincfs.so \
        tests/fixtures/framework-probe/incfs_file_profile.c -o "$work/libaether_incfs_file_profile.so"
    shasum -a 256 "$work/libaether_incfs_file_profile.so"
fi
