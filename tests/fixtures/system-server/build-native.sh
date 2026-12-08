#!/bin/sh
set -eu
cd "$(dirname "$0")/../../.."
. tests/fixtures/ndk.sh
[ "$#" -le 2 ] && [ "$#" -ge 1 ] || { echo "usage: $0 FRAMEWORK_ASSETS [hwui-policy|power-stats|istats|memtrack]" >&2; exit 2; }
[ -d "$1" ] || { echo "missing framework assets: $1" >&2; exit 2; }
aether_out="$1/libandroid_servers-selective.so"
aether_mode=${2:-selective}
aether_work=target/differential/aet-030/native-server
aether_upstream=target/differential/framework-probe/upstream
aether_bionic=target/differential/art/high-heap/aosp/bionic/libc/platform
aether_images=target/differential/art/high-heap-apex/files
mkdir -p "$aether_work" "$aether_upstream"
aether_source="$aether_upstream/com_android_server_SystemServer.cpp"
if [ ! -s "$aether_source" ]; then
    curl -fsSL 'https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/services/core/jni/com_android_server_SystemServer.cpp?format=TEXT' > "$aether_work/system-server.b64"
    base64 -D -i "$aether_work/system-server.b64" -o "$aether_source"
fi
test "$(shasum -a 256 "$aether_source" | cut -d ' ' -f1)" = ca8f71a16957244ff664799ac6ea3f7e937856db8610d85ef66087f341c3db85
test "$(shasum -a 256 "$aether_bionic/bionic/malloc.h" | cut -d ' ' -f1)" = 721f679a80c5f3ffd3c2d56aae050bfa0add32be773d066f11225641f08264a1
for aether_lib in /apex/com.android.runtime/lib64/bionic/libc.so \
                  /apex/com.android.art/lib64/libnativehelper.so /system/lib64/liblog.so; do
    aether_pin=$(awk -v path="$aether_lib" '$2 == path { print $1 }' tests/differential/art.lock)
    test "$(shasum -a 256 "$aether_images$aether_lib" | cut -d ' ' -f1)" = "$aether_pin"
done
sed -n -e '1,/^[[:space:]]*\*\//p' \
    -e '/^static void android_server_SystemServer_initZygoteChildHeapProfiling(/,/^}/p' \
    "$aether_source" > "$aether_work/heap-init.inc"
stage_frozen_aidl() (
    module_work=$1
    module_version=$2
    module_package=$3
    while read -r digest url relative; do
        input="$module_work/$relative"
        if [ ! -s "$input" ]; then
            mkdir -p "$(dirname "$input")"
            curl -fsSL --max-time 30 "$url?format=TEXT" -o "$input.b64"
            base64 -D -i "$input.b64" -o "$input"
        fi
        printf '%s  %s\n' "$digest" "$input" | shasum -a 256 -c
    done < "$4"
    mkdir -p "$module_work/gen" "$module_work/include"
    "$sdk_root/build-tools/35.0.0/aidl" --lang=ndk --structured --stability=vintf --version="$module_version" \
        --hash="$(cat "$module_work/aidl-v$module_version.hash")" -I "$module_work/aidl" \
        -o "$module_work/gen" -h "$module_work/include" "$module_work/aidl/$module_package/"*.aidl
)
set -- tests/fixtures/system-server/register_native.cpp
if [ "$aether_mode" = hwui-policy ] || [ "$aether_mode" = power-stats ] || [ "$aether_mode" = istats ] || [ "$aether_mode" = memtrack ]; then
    aether_out="${aether_out%selective.so}$aether_mode.so"
    aether_core=target/differential/aet-029/upstream/system-core
    aether_base=target/differential/art/high-heap/aosp/libbase-pin.tar.gz
    test "$(git -C "$aether_core" rev-parse HEAD)" = fc7bc8c4bfb4c6095e34ea784509dae56f25b486
    test -z "$(git -C "$aether_core" status --porcelain --untracked-files=no)"
    aether_pin=$(awk '$1 == "libbase" { print $4 }' tests/fixtures/dex-probe/art_high_heap/sources.lock)
    test "$(shasum -a 256 "$aether_base" | cut -d ' ' -f1)" = "$aether_pin"
    aether_pin=$(awk '$2 == "/system/lib64/libbase.so" { print $1 }' tests/differential/art.lock)
    test "$(shasum -a 256 "$aether_images/system/lib64/libbase.so" | cut -d ' ' -f1)" = "$aether_pin"
    aether_headers=$(mktemp -d "$aether_work/libbase.XXXXXXXX")
    trap 'rm -rf "$aether_headers"' EXIT
    tar -xzf "$aether_base" -C "$aether_headers"
    mkdir -p "$aether_work/platform-libcxx"
    sed 's/^#define _LIBCPP_ABI_NAMESPACE __ndk1$/#define _LIBCPP_ABI_NAMESPACE __1/' \
        "$ndk/toolchains/llvm/prebuilt/darwin-x86_64/sysroot/usr/include/c++/v1/__config_site" \
        > "$aether_work/platform-libcxx/__config_site"
    while read -r aether_pin aether_path aether_name; do
        aether_file="$aether_upstream/$aether_name"
        mkdir -p "$(dirname "$aether_file")"
        if [ ! -s "$aether_file" ]; then
            curl -fsSL "https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/libs/hwui/$aether_path?format=TEXT" > "$aether_work/hwui.b64"
            base64 -D -i "$aether_work/hwui.b64" -o "$aether_file"
        fi
        test "$(shasum -a 256 "$aether_file" | cut -d ' ' -f1)" = "$aether_pin"
    done <<'SOURCES'
4cd352ffc1b0e89eab8366516ced4dbfbd385b660a4a8b8d391abcb268d691be MemoryPolicy.cpp MemoryPolicy.cpp
07c589ccc914cf7b79ca771fc90e4e57583ce3da5df6063e0e39f564d92580e2 MemoryPolicy.h MemoryPolicy.h
cb1abde9443d82623e6aa7dd7e44d8a690804181f278c6878a579e04ad21d997 Properties.cpp Properties.cpp
85a935ef251781ac9d1a608949d3601be75e1ecd271d6d4637f0528bb8940936 Properties.h Properties.h
2034be7a3a0ec598427797dc3860f9c656179c65d19d3a2197b87904860d94fc jni/android_graphics_HardwareRenderer.cpp android_graphics_HardwareRenderer.cpp
e493ba363c0bf72fca567fb26623976c729ed157c2aafbb19470cdd7a7315adb utils/TimeUtils.h utils/TimeUtils.h
SOURCES
    sed -n -e '1,/^[[:space:]]*\*\//p' \
        -e '/^bool Properties::isLowRam =/p' -e '/^bool Properties::isSystemOrPersistent =/p' \
        "$aether_upstream/Properties.cpp" > "$aether_work/hwui-policy-state.inc"
    sed -n -e '1,/^[[:space:]]*\*\//p' \
        -e '/^static void android_view_ThreadedRenderer_setIsSystemOrPersistent(/,/^}/p' \
        "$aether_upstream/android_graphics_HardwareRenderer.cpp" > "$aether_work/hwui-policy-setter.inc"
    set -- "$@" -DAETHER_HWUI_POLICY -D__ANDROID_VNDK__ \
        -I"$aether_work/platform-libcxx" -I"$aether_upstream" -I"$aether_headers/include" \
        -I"$aether_core/libutils/include" -I"$aether_core/libcutils/include" \
        tests/fixtures/system-server/register_hwui_policy.cpp "$aether_upstream/MemoryPolicy.cpp" \
        "$aether_images/system/lib64/libbase.so" "$aether_images/system/lib64/libc++.so"
    if [ "$aether_mode" != hwui-policy ]; then
        aether_platform_lib="$(dirname "$aether_out")"
        aether_power_source=com_android_server_powerstats_PowerStatsService.cpp
        if [ ! -s "$aether_upstream/$aether_power_source" ]; then
            curl -fsSL --max-time 30 "https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/services/core/jni/$aether_power_source?format=TEXT" \
                -o "$aether_work/power-stats.b64"
            base64 -D -i "$aether_work/power-stats.b64" -o "$aether_upstream/$aether_power_source"
        fi
        test "$(shasum -a 256 "$aether_upstream/$aether_power_source" | cut -d ' ' -f1)" = cfdd602c5006f7ca5e5ac941cdec7cdad77956957e6a0bbf6e9dac5339740d0b
        sh tests/fixtures/system-server/fetch-power-stats-headers.sh "$aether_work/power-stats-headers"
        test "$(shasum -a 256 "$aether_platform_lib/android.hardware.power.stats@1.0.so" | cut -d ' ' -f1)" = 293567567cb8bc443176958c6e63a42a203ea962f609b27c22f17b9840e9d926
        set -- "$@" -DAETHER_POWER_STATS -I"$aether_work/power-stats-headers" \
            -I"$aether_core/libutils/binder/include" \
            -I target/differential/aet-029/upstream/system-logging/liblog/include \
            "$aether_upstream/$aether_power_source" "$aether_platform_lib/android.hardware.power.stats@1.0.so" \
            "$aether_platform_lib/libhidlbase.so" "$aether_images/system/lib64/libutils.so"
    fi
    if [ "$aether_mode" = istats ] || [ "$aether_mode" = memtrack ]; then
        aether_istats="$aether_work/istats-source"
        aether_native=target/differential/aet-029/upstream/frameworks-native
        test "$(git -C "$aether_native" rev-parse HEAD)" = f7274fca5e36082674740bc6c976f73c4578d009
        test -z "$(git -C "$aether_native" status --porcelain --untracked-files=all -- libs/binder/ndk)"
        stage_frozen_aidl "$aether_istats" 2 android/frameworks/stats tests/fixtures/system-server/istats-sources.lock
        sed -n -e '1,/^[[:space:]]*\*\//p' \
            -e '/^static void startStatsAidlService(/,/^}/p' \
            -e '/^static void startStatsHidlService(/,/^}/p' \
            -e '/^static void android_server_SystemServer_startIStatsService(/,/^}/p' \
            "$aether_source" > "$aether_istats/istats.inc"
        while read -r aether_pin aether_guest _start _end; do
            aether_library="$aether_platform_lib/${aether_guest##*/}"
            printf '%s  %s\n' "$aether_pin" "$aether_library" | shasum -a 256 -c
            set -- "$@" "$aether_library"
        done < tests/differential/activity-istats-native.lock
        set -- "$@" -DAETHER_ISTATS -I"$aether_istats" -I"$aether_istats/include" \
            -I"$aether_native/libs/binder/ndk/include_cpp" \
            -I"$aether_native/libs/binder/ndk/include_platform" \
            tests/fixtures/system-server/register_istats.cpp "$aether_images/system/lib64/libbinder_ndk.so"
    fi
    if [ "$aether_mode" = memtrack ]; then
        aether_memtrack="$aether_work/memtrack-source"
        stage_frozen_aidl "$aether_memtrack" 1 android/hardware/memtrack tests/fixtures/system-server/memtrack-sources.lock
        sed -n -e '1,/^[[:space:]]*\*\//p' \
            -e '/^static void android_server_SystemServer_startMemtrackProxyService(/,/^}/p' \
            "$aether_source" > "$aether_memtrack/memtrack.inc"
        while read -r aether_pin aether_guest _start _end; do
            aether_library="$aether_platform_lib/${aether_guest##*/}"
            printf '%s  %s\n' "$aether_pin" "$aether_library" | shasum -a 256 -c
            set -- "$@" "$aether_library"
        done < tests/differential/activity-memtrack-native.lock
        set -- "$@" -DAETHER_MEMTRACK -I"$aether_memtrack" -I"$aether_memtrack/include" \
            tests/fixtures/system-server/register_memtrack.cpp
    fi
elif [ "$aether_mode" != selective ]; then
    echo "invalid native SystemServer profile: $aether_mode" >&2
    exit 2
fi
"$ndk_bin/clang++" --target=aarch64-linux-android35 -std=c++20 -O2 -fPIC -shared \
    -ffixed-x18 -fno-rtti -fno-exceptions -nostdlib++ \
    -I"$aether_work" -isystem "$aether_bionic" -I"$aether_upstream/include" \
    -Wl,-z,defs,-z,now,-z,max-page-size=16384,--build-id=sha1,-soname,libandroid_servers.so \
    "$@" \
    "$aether_images/apex/com.android.runtime/lib64/bionic/libc.so" \
    "$aether_images/apex/com.android.art/lib64/libnativehelper.so" \
    "$aether_images/system/lib64/liblog.so" \
    -o "$aether_out"
shasum -a 256 "$aether_out"

if [ "$aether_mode" = hwui-policy ]; then
    aether_probe=target/differential/aet-030/hwui-policy-probe
    "$ndk_bin/clang++" --target=aarch64-linux-android35 -std=c++20 -O2 -fPIE -pie \
        -ffixed-x18 -fno-rtti -fno-exceptions -nostdlib++ -D__ANDROID_VNDK__ \
        -I"$aether_work/platform-libcxx" -I"$aether_upstream" -I"$aether_work" -I"$aether_headers/include" \
        -I"$aether_core/libutils/include" -I"$aether_core/libcutils/include" \
        -Wl,-z,defs,-z,now,-z,max-page-size=16384,--build-id=sha1 \
        tests/fixtures/system-server/hwui_policy_probe.cpp "$aether_upstream/MemoryPolicy.cpp" \
        "$aether_images/system/lib64/libbase.so" "$aether_images/system/lib64/libc++.so" \
        -o "$aether_probe"
    shasum -a 256 "$aether_probe"
fi
