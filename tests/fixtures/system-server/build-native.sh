#!/bin/sh
set -eu
cd "$(dirname "$0")/../../.."
. tests/fixtures/ndk.sh
[ "$#" -le 2 ] && [ "$#" -ge 1 ] || { echo "usage: $0 FRAMEWORK_ASSETS [hwui-policy|power-stats|istats|memtrack|meminfo|memory-pressure|incremental|suspend-blocker|power-init|power-bootstrap|private-display|display-color|display-events|display-device|display-xml|user-verity|package-signature|package-abi|package-settings|package-hint|package-vibrator|package-clock]" >&2; exit 2; }
[ -d "$1" ] || { echo "missing framework assets: $1" >&2; exit 2; }
aether_out="$1/libandroid_servers-selective.so"
aether_mode=${2:-selective}
aether_profile=$aether_mode
aether_variant=$aether_profile
aether_requested=$aether_variant
aether_package_signature=false
if [ "$aether_variant" = package-signature ] || [ "$aether_variant" = package-abi ] || [ "$aether_variant" = package-settings ] || [ "$aether_variant" = package-hint ] || [ "$aether_variant" = package-vibrator ] || [ "$aether_variant" = package-clock ]; then
    aether_variant=user-verity
    aether_package_signature=true
fi
case "$aether_variant" in suspend-blocker|power-init|power-bootstrap|private-display|display-color|display-events|display-device|display-xml|user-verity) aether_profile=incremental ;; esac
case "$aether_profile" in meminfo|memory-pressure|incremental) aether_mode=memtrack ;; esac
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
stage_pressure_source() (
    digest=$1 repo=$2 path=$3 name=$4
    input="$aether_upstream/$name"
    mkdir -p "$(dirname "$input")"
    if [ ! -s "$input" ]; then
        curl -fsSL --max-time 30 "https://android.googlesource.com/platform/$repo/+/android-15.0.0_r1/$path?format=TEXT" -o "$aether_work/meminfo.b64"
        base64 -D -i "$aether_work/meminfo.b64" -o "$input"
    fi
    printf '%s  %s\n' "$digest" "$input" | shasum -a 256 -c
)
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
    aether_out="${aether_out%selective.so}$aether_requested.so"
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
    if [ "$aether_profile" = meminfo ] || [ "$aether_profile" = memory-pressure ] || [ "$aether_profile" = incremental ]; then
        while read -r digest repo path name; do
            stage_pressure_source "$digest" "$repo" "$path" "$name"
        done <<'SOURCES'
4214f7e63f952bc8659a5aa8a21f5733cf82351a488f881c269f215d6890b425 frameworks/base core/jni/android_os_Debug.cpp android_os_Debug.cpp
3076bc948aafa07aef3ce4f86bfae99f2abf233aed745be3f8a94117fc30a104 system/memory/libmeminfo include/meminfo/sysmeminfo.h sysmeminfo.h
SOURCES
        sed -n -e '1,/^[[:space:]]*\*\//p' \
            -e '/^\/\/ The 1:1 mapping of MEMINFO_/,/^};/p' \
            -e '/^static void android_os_Debug_getMemInfo(/,/^}/p' \
            "$aether_upstream/android_os_Debug.cpp" > "$aether_work/debug-meminfo.inc"
        aether_pin=$(awk '$2 == "/system/lib64/libmeminfo.so" {print $1}' tests/differential/activity-runtime-native.lock)
        printf '%s  %s\n' "$aether_pin" "$aether_platform_lib/libmeminfo.so" | shasum -a 256 -c
        set -- "$@" -DAETHER_MEMINFO tests/fixtures/system-server/register_meminfo.cpp "$aether_platform_lib/libmeminfo.so"
    fi
    if [ "$aether_profile" = memory-pressure ] || [ "$aether_profile" = incremental ]; then
        while read -r digest repo path name; do
            stage_pressure_source "$digest" "$repo" "$path" "$name"
        done <<'SOURCES'
e4200468677e1303cdd281c8d63f7781404596a1c0cba4bbc6bf232aedebe16c system/memory/libmeminfo include/meminfo/androidprocheaps.h meminfo/androidprocheaps.h
4c80bd72a6424b550ea908dfe95f5a9b80d687b8e6ecc84916c2e5c94127c509 system/memory/libmemtrack include/memtrack/memtrack.h memtrack/memtrack.h
18e13a8708ea3e5f0ca475482dfb1e83c1b7a22ff7ced9e76b2e59b3e3f1dede frameworks/base core/jni/android_util_FileObserver.cpp android_util_FileObserver.cpp
61743c72d2c3a23451523c9c6873007c5a3018854af461de58146677792df7d0 frameworks/base services/core/jni/com_android_server_am_BatteryStatsService.cpp com_android_server_am_BatteryStatsService.cpp
b9c1c33619049a88d7c7d9f7363e148b22a765ecc60ccc6cda70070e61610628 frameworks/base services/core/jni/com_android_server_am_OomConnection.cpp com_android_server_am_OomConnection.cpp
c365d1ddd57401f3059146b46e9ca87759e61c2f09d60e06e2b57540c3983b98 frameworks/base services/core/jni/com_android_server_am_LowMemDetector.cpp com_android_server_am_LowMemDetector.cpp
cb02538ba8a85a2158acce9f312c83fef951e9df0675db58f2c6adcdaa5c7c0c system/memory/libmeminfo libmemevents/include/memevents/memevents.h memevents/memevents.h
7bbd17e326480609faf4513f42ca96a0dce532054e4c0397fda1724ab3ecc770 system/memory/libmeminfo libmemevents/include/memevents/bpf_types.h memevents/bpf_types.h
e1186f5e07995cd7904304e4db5a90d61c564ce9f1661d40f545937a84de6a96 system/memory/lmkd libpsi/include/psi/psi.h psi/psi.h
SOURCES
        while read -r digest path _start _end; do
            printf '%s  %s\n' "$digest" "$aether_platform_lib/${path##*/}" | shasum -a 256 -c
        done < tests/differential/activity-memory-pressure-native.lock
        # Keep the original field validation and PID-based memory collector.
        sed -n -e '1,/^[[:space:]]*\*\//p' \
            -e '/^using namespace android::meminfo;/,/^static jfieldID hasSwappedOutPss_field;/p' \
            -e '/^struct graphics_memory_pss$/,/^static void android_os_Debug_getDirtyPages(/ { /^static void android_os_Debug_getDirtyPages(/!p; }' \
            -e '/^int register_android_os_Debug(/,/^}/p' \
            "$aether_upstream/android_os_Debug.cpp" > "$aether_work/debug-process.inc"
        sed -n -e '1,/^[[:space:]]*\*\//p' \
            -e '/^std::mutex gPowerStatsHalMutex;/,/^sp<PowerHalDeathRecipient> gDeathRecipient/p' \
            -e '/^static bool checkPowerStatsHalResultLocked(/,/^static const JNINativeMethod method_table/ { /^static const JNINativeMethod method_table/!p; }' \
            -e '/^int register_android_server_BatteryStatsService(/,/^}/p' \
            "$aether_upstream/com_android_server_am_BatteryStatsService.cpp" > "$aether_work/battery-rails.inc"
        test "$(shasum -a 256 "$aether_platform_lib/libmemtrack.so" | cut -d' ' -f1)" = 3696d467a21782cfb02d807e995990cfc2e98a0310c6f4a8026051457b53fd26
        set -- "$@" tests/fixtures/system-server/register_process_stats.cpp \
            tests/fixtures/system-server/register_battery_rails.cpp "$aether_platform_lib/libmemtrack.so"
        # Only the upstream JNI wrappers are needed by this registration unit.
        test "$(shasum -a 256 "$aether_upstream/jni_wrappers.h" | cut -d' ' -f1)" = d5bde485332cec5df45d31d86917b3edeb4af6195f4c0ed6cf229b873cdb4002
        sed 's|^#include <core_jni_helpers.h>|#include "jni_wrappers.h"|' \
            "$aether_upstream/com_android_server_am_OomConnection.cpp" > "$aether_work/oom-connection.cpp"
        sed 's|^#include "core_jni_helpers.h"|#include "jni_wrappers.h"|' \
            "$aether_upstream/android_util_FileObserver.cpp" > "$aether_work/file-observer.cpp"
        set -- "$@" "$aether_work/file-observer.cpp" -DAETHER_MEMORY_PRESSURE -I"$aether_upstream/include_platform" \
            -I"$aether_upstream/header_only_include" -include type_traits \
            "$aether_upstream/com_android_server_am_LowMemDetector.cpp" \
            "$aether_work/oom-connection.cpp" \
            "$aether_platform_lib/libmemevents.so" "$aether_platform_lib/libpsi.so"
    fi
    if [ "$aether_profile" = incremental ]; then
        service="$aether_platform_lib/service.incremental.so"
        printf '%s  %s\n' f685dd87a27078b3c4e6a6e6e96e274fa77647697ae880ad38dbc7cd80958fee "$service" | shasum -a 256 -c
        sed -n '/^static jlong android_server_SystemServer_startIncrementalService(/,/^}/p' \
            "$aether_source" > "$aether_work/incremental-start.inc"
        set -- "$@" -DAETHER_INCREMENTAL "$service"
        if [ "$aether_variant" != incremental ]; then
            power_jni=com_android_server_power_PowerManagerService.cpp
            stage_pressure_source d7dd3775dc7d24cca91f971d7b78c55f4d1e8bcfe4dfcdb9c56ce2b1bd3f0625 frameworks/base "services/core/jni/$power_jni" "$power_jni"
            sed -n '/{"nativeAcquireSuspendBlocker"/{p;n;p;}; /{"nativeReleaseSuspendBlocker"/{p;n;p;}' \
                "$aether_upstream/$power_jni" > "$aether_work/suspend-blocker-methods.inc"
            if [ "$aether_variant" != suspend-blocker ]; then
                if [ "$aether_variant" != power-init ]; then set -- "$@" -DAETHER_POWER_BOOTSTRAP; fi
                if [ "$aether_variant" = private-display ] || [ "$aether_variant" = display-color ] || [ "$aether_variant" = display-events ] || [ "$aether_variant" = display-device ] || [ "$aether_variant" = display-xml ] || [ "$aether_variant" = user-verity ]; then
                    set -- "$@" -DAETHER_PRIVATE_DISPLAY tests/fixtures/system-server/private_display.cpp
                fi
                if [ "$aether_variant" = display-color ] || [ "$aether_variant" = display-events ] || [ "$aether_variant" = display-device ] || [ "$aether_variant" = display-xml ] || [ "$aether_variant" = user-verity ]; then
                    stage_pressure_source 87ebe31838898cd7960d0e476e50665fcbb8e2a84e36aa3866a209c6147fe1ba frameworks/base libs/hwui/jni/android_graphics_ColorSpace.cpp android_graphics_ColorSpace.cpp
                    sed -n -e '1,/^[[:space:]]*\*\//p' \
                        -e '/^static void unref_colorSpace(/,/^};/ { /skcms_Matrix3x3 xyzMatrix = getNativeXYZMatrix/i\
    if (!xyzD50) { jniThrowNullPointerException(env, "xyzD50"); return 0; }
                            p
                            /skcms_Matrix3x3 xyzMatrix = getNativeXYZMatrix/a\
    if (env->ExceptionCheck()) return 0;
                        }' "$aether_upstream/android_graphics_ColorSpace.cpp" > "$aether_work/rgb-jni.inc"
                    if [ "$aether_variant" = display-events ] || [ "$aether_variant" = display-device ] || [ "$aether_variant" = display-xml ] || [ "$aether_variant" = user-verity ]; then
                        if [ "$aether_variant" = display-device ] || [ "$aether_variant" = display-xml ] || [ "$aether_variant" = user-verity ]; then
                            if [ "$aether_variant" = display-xml ] || [ "$aether_variant" = user-verity ]; then
                                stage_pressure_source 0eadd36c6991d684811ef5f276c7b39003a71f25eb45e8f863cd093397a86270 frameworks/base core/jni/android_util_CharsetUtils.cpp android_util_CharsetUtils.cpp
                                if [ "$aether_variant" = user-verity ]; then
                                    stage_pressure_source 372d5e9568db0ed8ee7f5529c26c9e2c03009f8d77b8cef61c03d1b683a98fa2 frameworks/base core/jni/com_android_internal_security_VerityUtils.cpp VerityUtils.cpp
                                    sed -n -e '1,/^[[:space:]]*\*\//p' -e '/^int enableFsverityForFd(/,/^}/p' "$aether_upstream/VerityUtils.cpp" > "$aether_work/enable-verity.inc"
                                    if "$aether_package_signature"; then
                                        stage_pressure_source 2e3bed67c6ab61214ddec38b7bb0f261bd9def586b81bd02c01ed6c5a8d416ce frameworks/base core/jni/android_os_incremental_IncrementalManager.cpp IncrementalManager.cpp
                                        stage_pressure_source 82856bd1cb1dcc07d9e20c8d4f7923da26ba327d2626f41d7f6cbf1a812c0a7a system/incremental_delivery incfs/include/incfs_ndk.h incfs_ndk.h
                                        sed -n -e '1,/^[[:space:]]*\*\//p' -e '/^static jboolean native[A-Za-z0-9]*(/,/^}/p' -e '/^static jbyteArray nativeUnsafeGetFileSignature(/,/^}/p' "$aether_upstream/IncrementalManager.cpp" > "$aether_work/incfs-signature.inc"
                                        printf '%s  %s\n' 4d38aad1fc3a99015467b639a3eabf8e2d9c705f6fd59583b4b6ab38c0163d19 "$aether_platform_lib/libincfs.so" | shasum -a 256 -c
                                        if [ "$aether_requested" = package-abi ] || [ "$aether_requested" = package-settings ] || [ "$aether_requested" = package-hint ] || [ "$aether_requested" = package-vibrator ] || [ "$aether_requested" = package-clock ]; then
                                            stage_pressure_source 488f308fae0705b539d0fb55252c538b708147f8075097b5eceb631eedac34ec frameworks/base core/jni/com_android_internal_content_NativeLibraryHelper.cpp NativeLibraryHelper.cpp
                                            header_archive="$aether_upstream/androidfw-headers.tar.gz"
                                            printf '%s  %s\n' 221e13899129c1d7e99e2149cdadfec06b7675320e863006a717673146fa31da "$header_archive" 531aeb9ca7669816dff2d93cb31e3fe1051d3d844b3bc7a389358549ff49bced "$aether_platform_lib/libandroidfw.so" | shasum -a 256 -c
                                            mkdir -p "$aether_work/package-headers/androidfw"
                                            tar -xzf "$header_archive" -C "$aether_work/package-headers/androidfw"
                                            sed -n -e '1,/^[[:space:]]*\*\//p' -e '/^enum install_status_t/,/^};/p' -e '/^class NativeLibrariesIterator {/,/^};/p' -e '/^static int findSupportedAbi(/,/^}/p' -e '/^enum bitcode_scan_result_t/,/^};/p' "$aether_upstream/NativeLibraryHelper.cpp" > "$aether_work/package-abi.inc"
                                            for method in findSupportedAbi hasRenderscriptBitcode openApk close; do
                                                case "$method" in
                                                    openApk) result=jlong ;;
                                                    close) result=void ;;
                                                    *) result=jint ;;
                                                esac
                                                sed -n "/^com_android_internal_content_NativeLibraryHelper_${method}(/,/^}/p" "$aether_upstream/NativeLibraryHelper.cpp" | sed "1s/^/static $result /" >> "$aether_work/package-abi.inc"
                                            done
                                            set -- "$@" -DAETHER_PACKAGE_ABI -I"$aether_work/package-headers" -I"$aether_upstream/fw-headers" tests/fixtures/system-server/register_package_abi.cpp "$aether_platform_lib/libandroidfw.so"
                                            if [ "$aether_requested" = package-settings ] || [ "$aether_requested" = package-hint ] || [ "$aether_requested" = package-vibrator ] || [ "$aether_requested" = package-clock ]; then
                                                # Settings labels packages.list through the original JNI and libselinux.
                                                stage_pressure_source ccac7c3abd2a69bb87f2268ee38dd7a6b1a7b0ce6a353614134f036202841d98 frameworks/base core/jni/android_os_SELinux.cpp android_os_SELinux.cpp
                                                stage_pressure_source 42f7313a4072edcb453c3045904516adf8cc0546c47067b0b37760843954010d external/selinux libselinux/include/selinux/selinux.h selinux/selinux.h
                                                stage_pressure_source d71a708a73cfd72479a3404c6b6418bc60361b1059c598fe1354b2fdf10fec73 external/selinux libselinux/include/selinux/android.h selinux/android.h
                                                stage_pressure_source 64e135b584421f70f188f01af89ec54b991e096f15245450a029e451bf8ffa6f external/selinux libselinux/include/selinux/label.h selinux/label.h
                                                sed 's|^#include "core_jni_helpers.h"|#include "jni_wrappers.h"|' \
                                                    "$aether_upstream/android_os_SELinux.cpp" > "$aether_work/selinux.cpp"
                                                selinux="$aether_images/system/lib64/libselinux.so"
                                                aether_pin=$(awk '$2 == "/system/lib64/libselinux.so" { print $1 }' tests/differential/art.lock)
                                                printf '%s  %s\n' "$aether_pin" "$selinux" | shasum -a 256 -c
                                                # ActivityManager reaches lmkd through the original LocalSocket JNI and libcutils.
                                                stage_pressure_source dd57a641ee3794e13dc9f603b1ef5ef1f644dac8baa61520e9a6b1c1aa5c394f frameworks/base core/jni/android_net_LocalSocketImpl.cpp android_net_LocalSocketImpl.cpp
                                                cutils="$aether_images/system/lib64/libcutils.so"
                                                aether_pin=$(awk '$2 == "/system/lib64/libcutils.so" { print $1 }' tests/differential/art.lock)
                                                printf '%s  %s\n' "$aether_pin" "$cutils" | shasum -a 256 -c
                                                set -- "$@" -DAETHER_PACKAGE_SETTINGS "$aether_work/selinux.cpp" "$selinux" "$aether_upstream/android_net_LocalSocketImpl.cpp" "$cutils"
                                                # ResourcesManagerService times the resources that libandroidfw opens.
                                                stage_pressure_source a102f91aa6e4b2789755ed10269e3a4eda5f99ce4e88d3a6339ddd1df6c9da99 frameworks/base core/jni/android_content_res_ResourceTimer.cpp android_content_res_ResourceTimer.cpp
                                                fmt_archive="$aether_upstream/fmt-headers.tar.gz"
                                                printf '%s  %s\n' 6ebe768d5cbf9e2cb60f2d8f408a55c796754f81fbb2b56177a4fd90af6ec664 "$fmt_archive" | shasum -a 256 -c
                                                mkdir -p "$aether_work/package-headers/fmt"
                                                tar -xzf "$fmt_archive" -C "$aether_work/package-headers/fmt"
                                                sed 's|^#include <core_jni_helpers.h>|#include "jni_wrappers.h"|' \
                                                    "$aether_upstream/android_content_res_ResourceTimer.cpp" > "$aether_work/resource-timer.cpp"
                                                set -- "$@" -DFMT_HEADER_ONLY "$aether_work/resource-timer.cpp"
                                                # The class loader of SettingsProvider gets its linker namespace from the
                                                # libnativeloader that ART itself uses.
                                                stage_pressure_source ce47776a5b1fb1c8096665626fa9d7ff31dc9064a29fb884a2c6cc87e5b94af8 frameworks/base core/jni/com_android_internal_os_ClassLoaderFactory.cpp com_android_internal_os_ClassLoaderFactory.cpp
                                                stage_pressure_source 99716ae91a60b4380f001508fc4c041882f3f82f10b5b85b01af8a129b6979f5 art libnativeloader/include/nativeloader/native_loader.h nativeloader/native_loader.h
                                                nativeloader="$aether_images/apex/com.android.art/lib64/libnativeloader.so"
                                                aether_pin=$(awk '$2 == "/apex/com.android.art/lib64/libnativeloader.so" { print $1 }' tests/differential/art.lock)
                                                printf '%s  %s\n' "$aether_pin" "$nativeloader" | shasum -a 256 -c
                                                sed 's|^#include "core_jni_helpers.h"|#include "jni_wrappers.h"|' \
                                                    "$aether_upstream/com_android_internal_os_ClassLoaderFactory.cpp" > "$aether_work/class-loader-factory.cpp"
                                                set -- "$@" "$aether_work/class-loader-factory.cpp" "$nativeloader"
                                                # BatteryService creates the HIDL callback of the old battery HAL even when
                                                # it uses the new one. Its class is the original HwBinder JNI over libhidlbase.
                                                stage_pressure_source 390292c7b5ffab2dac986ce694f88219803ca29fa33787065b22bd42b6de758c frameworks/base core/jni/android_os_HidlMemory.cpp hwbinder-jni/android_os_HidlMemory.cpp
                                                stage_pressure_source 23cd2b6d4015ad06ebc2daed6a8ffc4836f583985a9e30e8c0dd32fc007159a1 frameworks/base core/jni/android_os_HidlMemory.h hwbinder-jni/android_os_HidlMemory.h
                                                stage_pressure_source e459b562d190a06564414a2e92055121698f379f135247d5155c6b4d76101ef7 frameworks/base core/jni/android_os_HwBinder.cpp hwbinder-jni/android_os_HwBinder.cpp
                                                stage_pressure_source f58d8a927f31545314899c245cb170d8ba1773cce0f8a21a0e70fa85762a522a frameworks/base core/jni/android_os_HwBinder.h hwbinder-jni/android_os_HwBinder.h
                                                stage_pressure_source eace2a7b9a02cab2e65306bf5bdc1d6ba91d2f2925d035a68be9d3106c6fa5cd frameworks/base core/jni/android_os_HwBlob.cpp hwbinder-jni/android_os_HwBlob.cpp
                                                stage_pressure_source b2997db075031b04c684faf8c11fb86b87867caa93ba7dca724e2a5ec5135ac1 frameworks/base core/jni/android_os_HwBlob.h hwbinder-jni/android_os_HwBlob.h
                                                stage_pressure_source 6d044343fe4376711d8b416e785bd06a268eb8d3ca20f06e3d94547c9160431a frameworks/base core/jni/android_os_HwParcel.cpp hwbinder-jni/android_os_HwParcel.cpp
                                                stage_pressure_source 3cfe56cb6352e2d0e841e834c621232b7c702067f6e57bdc4d2b97e8a3a8a64c frameworks/base core/jni/android_os_HwParcel.h hwbinder-jni/android_os_HwParcel.h
                                                stage_pressure_source 7dd3322fe7fba4a5243a6d1c33a315ae3b34f7d06cd5b725645f456efce985dc frameworks/base core/jni/android_os_HwRemoteBinder.cpp hwbinder-jni/android_os_HwRemoteBinder.cpp
                                                stage_pressure_source 23804a9dea6339cb90f9fc64682f475b00bce026cc611ba483c8c745d77209f2 frameworks/base core/jni/android_os_HwRemoteBinder.h hwbinder-jni/android_os_HwRemoteBinder.h
                                                stage_pressure_source d5a46dcfdf95886a00e6fe0728f720a15ff016b1c0c964284855641d1e85a1e1 frameworks/base core/jni/android_os_NativeHandle.cpp hwbinder-jni/android_os_NativeHandle.cpp
                                                stage_pressure_source eb9604887ceeaba52d90f41cc769ebd4a9b80773d7dd0600c50e788e6c21158c frameworks/base core/jni/android_os_NativeHandle.h hwbinder-jni/android_os_NativeHandle.h
                                                stage_pressure_source 0747ca4b21aa119feee3a820efaf62898876cbc3f4b9a40ec0a40885fa23564f frameworks/base core/jni/hwbinder/EphemeralStorage.cpp hwbinder-jni/hwbinder/EphemeralStorage.cpp
                                                stage_pressure_source 9becb5db0a48cc037f5c4a460fadcd881347b1e55b4a50df923fdf0de815a8b9 frameworks/base core/jni/hwbinder/EphemeralStorage.h hwbinder-jni/hwbinder/EphemeralStorage.h
                                                sh tests/fixtures/system-server/fetch-power-stats-headers.sh "$aether_work/hwbinder-headers" tests/fixtures/system-server/hwbinder-headers.lock
                                                binder_jni=target/differential/framework-probe/libaether_system_server_binder_pool.so
                                                printf '%s  %s\n' 08dc07e0856b19678d5decd813b6dd136c6b06ce9e1da692394835204bf56f15 "$binder_jni" | shasum -a 256 -c
                                                mkdir -p "$aether_work/hwbinder-jni"
                                                set -- "$@" -I"$aether_upstream/hwbinder-jni" -I"$aether_work/hwbinder-headers" -Itarget/differential/aet-029/upstream/frameworks-native/libs/binder/include "$binder_jni" "$aether_upstream/hwbinder-jni/hwbinder/EphemeralStorage.cpp"
                                                for hw_unit in HwBinder HwBlob HwParcel HwRemoteBinder NativeHandle HidlMemory; do
                                                    sed -e 's|^#include "core_jni_helpers.h"|#include "jni_wrappers.h"\n#include <nativehelper/ScopedUtfChars.h>|' \
                                                        -e 's|^#include "android_util_Binder.h".*|#include <binder/IBinder.h>\nnamespace android { void binder_report_exception(JNIEnv*, jthrowable, const char*); }|' \
                                                        -e 's|^#include <android_runtime/AndroidRuntime.h>|namespace android { JNIEnv* binderFrameworkEnv(); }|' \
                                                        -e 's/AndroidRuntime::getJNIEnv()/binderFrameworkEnv()/' \
                                                        -e '/^using android::AndroidRuntime;/d' \
                                                        "$aether_upstream/hwbinder-jni/android_os_$hw_unit.cpp" > "$aether_work/hwbinder-jni/$hw_unit.cpp"
                                                    set -- "$@" "$aether_work/hwbinder-jni/$hw_unit.cpp"
                                                done
                                                # The databases of the session open through the original SQLite of the image and
                                                # its original JNI.
                                                stage_pressure_source e04f3c0f3995087a658b74f88dd4f22f902454ebf56da533c78db5297eaaac78 frameworks/base core/jni/android_database_SQLiteCommon.cpp sqlite-jni/android_database_SQLiteCommon.cpp
                                                stage_pressure_source 5addef1636eeea530aee5c17e54674d8754f12b1f274e24ef4bb7934ae514368 frameworks/base core/jni/android_database_SQLiteCommon.h sqlite-jni/android_database_SQLiteCommon.h
                                                stage_pressure_source 453e22a15007df4b3113d470c0bab39d562faac31d352f23a192ca6a87f3030a frameworks/base core/jni/android_database_SQLiteConnection.cpp sqlite-jni/android_database_SQLiteConnection.cpp
                                                stage_pressure_source 766bc174d1c00dfdac7c98d6610c68a50fbc8b739be5fe718430455b8ae5c967 frameworks/base core/jni/android_database_SQLiteDebug.cpp sqlite-jni/android_database_SQLiteDebug.cpp
                                                stage_pressure_source 63f87aaa7f5c70a92af4aa7a79e40574c85810b44a033c248d2de2d59d259124 frameworks/base core/jni/android_database_SQLiteGlobal.cpp sqlite-jni/android_database_SQLiteGlobal.cpp
                                                stage_pressure_source 4d5601c80698059b76dacda1b36d707d1e9c84f4c11df942b41acbe58f98bdf3 frameworks/base core/jni/android_database_SQLiteRawStatement.cpp sqlite-jni/android_database_SQLiteRawStatement.cpp
                                                stage_pressure_source 060146762a0d5ab9118c4cad50683fbf1b6c75a55e0196288efe24c9a092b9d0 frameworks/base core/jni/android_database_CursorWindow.cpp sqlite-jni/android_database_CursorWindow.cpp
                                                stage_pressure_source b68bd370cce54abbeb822d3f05423064688ca091c438c5a4ec4fc8f31c026794 external/sqlite dist/sqlite-autoconf-3440300/sqlite3.h sqlite-jni/sqlite3.h
                                                stage_pressure_source 4fddda110375d61c57bf571e9f6e6b8347c704dd7d0aded6b5dc38dc28c1c4ee external/sqlite android/sqlite3_android.h sqlite-jni/sqlite3_android.h
                                                sqlite="$aether_platform_lib/libsqlite.so"
                                                printf '%s  %s\n' 126f97fd7ed9faef973dc44c6196595c371e01f880e2878d6fed92b6bea9aa77 "$sqlite" | shasum -a 256 -c
                                                mkdir -p "$aether_work/sqlite-jni"
                                                for sqlite_unit in CursorWindow SQLiteCommon SQLiteConnection SQLiteDebug SQLiteGlobal SQLiteRawStatement; do
                                                    sed -e 's|^#include [<"]core_jni_helpers.h[>"]|#include "jni_wrappers.h"\n#include <nativehelper/ScopedLocalRef.h>\n#include <nativehelper/ScopedUtfChars.h>|' \
                                                        -e 's|^#include <android_runtime/AndroidRuntime.h>|namespace android { JNIEnv* binderFrameworkEnv(); }|' \
                                                        -e '/^#include <android_runtime\/Log.h>/d' \
                                                        -e 's/AndroidRuntime::getJNIEnv()/binderFrameworkEnv()/' \
                                                        "$aether_upstream/sqlite-jni/android_database_$sqlite_unit.cpp" > "$aether_work/sqlite-jni/$sqlite_unit.cpp"
                                                    set -- "$@" "$aether_work/sqlite-jni/$sqlite_unit.cpp"
                                                done
                                                set -- "$@" -I"$aether_upstream/sqlite-jni" "$sqlite"
                                                # SettingsProvider reads its first volumes from AudioSystem, whose limits are
                                                # constants of the original JNI.
                                                stage_pressure_source 2b3eb19d95bd8607a49024f841cbc29a02a0e2bd204dffe61967183466c58592 frameworks/base core/jni/android_media_AudioSystem.cpp audio/android_media_AudioSystem.cpp
                                                stage_pressure_source fb568c511413ba80cf891d2eaf1c9bd58af76b086fad1ba0db8b9a222b389a26 system/media audio/include/system/audio.h audio/audio.h
                                                sed -n -e '1,/^[[:space:]]*\*\//p' -e '/^enum {$/{N;/FCC_1 = 1/!d;:limits' -e 'N;/\n};/!b limits' -e 'p;}' \
                                                    "$aether_upstream/audio/audio.h" > "$aether_work/audio-capabilities.inc"
                                                sed -nE '/^static jint android_media_AudioSystem_getM(ax|in)(ChannelCount|SampleRate)\(/,/^}/p' \
                                                    "$aether_upstream/audio/android_media_AudioSystem.cpp" >> "$aether_work/audio-capabilities.inc"
                                                set -- "$@" tests/fixtures/system-server/register_audio_capabilities.cpp
                                                # SettingsProvider shares the version of each setting through ashmem.
                                                stage_pressure_source 367c226d42805a0179df3f31558a657d85f2176ceaaf4a793366fe4838e495d3 frameworks/base core/jni/android_util_MemoryIntArray.cpp android_util_MemoryIntArray.cpp
                                                sed 's|^#include "core_jni_helpers.h"|#include "jni_wrappers.h"\n#include <atomic>\n#include <new>|' \
                                                    "$aether_upstream/android_util_MemoryIntArray.cpp" > "$aether_work/memory-int-array.cpp"
                                                set -- "$@" "$aether_work/memory-int-array.cpp"
                                                # CachedAppOptimizer asks the original libprocessgroup whether the cgroup freezer exists.
                                                stage_pressure_source 844f630e4324b25e6b7c6fc3f07c1b47c657261c676e8fa915b8cf2129b83830 frameworks/base services/core/jni/com_android_server_am_CachedAppOptimizer.cpp com_android_server_am_CachedAppOptimizer.cpp
                                                stage_pressure_source 6a51d83ab5558c3a2ebae25dd298893bbf893d45ed84ca76bd044ac9eaf52bcd system/core libprocessgroup/include/processgroup/processgroup.h processgroup/processgroup.h
                                                stage_pressure_source 91cf7464304d8f8760c1e6b4f18ee7d5f45bb35ae42d73ec0088195e8975be75 system/memory/libmeminfo include/meminfo/procmeminfo.h meminfo/procmeminfo.h
                                                stage_pressure_source f7574ad2d45f0c07a7668f7d95fdf255cd766b8e124f92d0eec1842485bfc7b3 system/memory/libmeminfo include/meminfo/meminfo.h meminfo/meminfo.h
                                                stage_pressure_source 3076bc948aafa07aef3ce4f86bfae99f2abf233aed745be3f8a94117fc30a104 system/memory/libmeminfo include/meminfo/sysmeminfo.h meminfo/sysmeminfo.h
                                                # The declarations sit behind the VNDK guard that this profile defines for other headers.
                                                sed -e '/^#include <android_runtime\/AndroidRuntime.h>/s|.*|#include "jni_wrappers.h"|' \
                                                    -e 's|^#include <processgroup/processgroup.h>|#undef __ANDROID_VNDK__\n&|' \
                                                    "$aether_upstream/com_android_server_am_CachedAppOptimizer.cpp" > "$aether_work/cached-app-optimizer.cpp"
                                                processgroup="$aether_images/system/lib64/libprocessgroup.so"
                                                binder="$aether_images/system/lib64/libbinder.so"
                                                printf '%s  %s\n' f35857ced420d1327f32692b3ee7d987599e942caa0af8e42c96593a6c4fa1e3 "$processgroup" \
                                                    6cf17e8f81892df1cf6c04907e7345256689dbc531faac000b7ca1f0e7564b30 "$binder" | shasum -a 256 -c
                                                set -- "$@" "$aether_work/cached-app-optimizer.cpp" "$processgroup" "$binder"
                                                # BatteryService turns the charging light off through the original JNI.
                                                stage_pressure_source eab79a4f046acbdd9ca9dc3526acb8b57d0f04f313c30c006564fb65347c0dd3 frameworks/base services/core/jni/com_android_server_lights_LightsService.cpp com_android_server_lights_LightsService.cpp
                                                sed '/^#include "android_runtime\/AndroidRuntime.h"/d' "$aether_upstream/com_android_server_lights_LightsService.cpp" > "$aether_work/lights.cpp"
                                                lights="$aether_platform_lib/android.hardware.light@2.0.so"
                                                printf '%s  %s\n' 436b22899b8b8bcf258102b125dc8bb733df0374b8566fbdb60a8c776f642908 "$lights" | shasum -a 256 -c
                                                set -- "$@" "$aether_work/lights.cpp" "$lights"
                                            fi
                                        fi
                                        set -- "$@" -DAETHER_PACKAGE_SIGNATURE tests/fixtures/system-server/register_incfs_signature.cpp "$aether_platform_lib/libincfs.so"
                                    fi
                                    set -- "$@" -DAETHER_USER_VERITY tests/fixtures/system-server/register_verity.cpp
                                fi
                                set -- "$@" -DAETHER_DISPLAY_XML tests/fixtures/system-server/register_charset.cpp
                            fi
                            set -- "$@" -DAETHER_DISPLAY_DEVICE tests/fixtures/system-server/display_device.cpp
                        fi
                        queue=target/differential/framework-probe/libaether_framework_queue.so
                        printf '%s  %s\n' 25a58c402572b5feb1c204b5603d5ee52fc08f4ea02da0201fd2eb86d320c153 "$queue" | shasum -a 256 -c
                        printf '%s  %s\n' 64d3ba4847e7ea6b82bacd6d626e3e920e540c1026bcae6da10858f1efb89ce1 "$aether_upstream/android_os_MessageQueue.h" | shasum -a 256 -c
                        git -C "$aether_core" archive HEAD libsystem/include/system > "$aether_headers/libsystem.tar"
                        tar -xf "$aether_headers/libsystem.tar" -C "$aether_headers"
                        if [ "$aether_requested" = package-clock ]; then
                            set -- "$@" -DAETHER_HEADLESS_VSYNC -I"$aether_headers/libsystem/include" \
                                -DAETHER_DISPLAY_EVENTS tests/fixtures/system-server/display_vsync.cpp "$queue"
                        else
                            set -- "$@" -I"$aether_headers/libsystem/include" \
                                -DAETHER_DISPLAY_EVENTS tests/fixtures/system-server/display_events.cpp "$queue"
                        fi
                    fi
                    sh tests/fixtures/system-server/build-color-space.sh "$aether_work"
                    set -- "$@" -DAETHER_COLOR_SPACE -DNDEBUG -Itarget/differential/aet-030/skia-color -Itarget/differential/aet-030/skia-color/android -Itarget/differential/aet-030/skia-color/include/config \
                        tests/fixtures/system-server/register_color_space.cpp "$aether_work/color-space/SkChecksum.o" "$aether_work/color-space/SkColorSpace.o" "$aether_work/color-space/skcms.o" -Wl,--gc-sections
                fi
                sh tests/fixtures/system-server/fetch-power-stats-headers.sh "$aether_work/power-hal-headers" tests/fixtures/system-server/power-init-headers.lock
                hidl_power="$aether_platform_lib/android.hardware.power@1.0.so"
                printf '%s  %s\n' aae017560fc7badd0458928ea240f4022bf613a52699471ee292b9483a18bb61 "$hidl_power" | shasum -a 256 -c
                set -- "$@" -DAETHER_POWER_INIT -I"$aether_work/power-hal-headers" tests/fixtures/system-server/power_init.cpp "$hidl_power"
                if [ "$aether_requested" = package-hint ] || [ "$aether_requested" = package-vibrator ] || [ "$aether_requested" = package-clock ]; then
                    hint="$aether_platform_lib/libpowermanager.so"
                    printf '%s  %s\n' 810ab43729706d2b9867b69a56328c09089f81fe6ed5bda23c5f06251bc3f9bf "$hint" | shasum -a 256 -c
                    sh tests/fixtures/system-server/build-hint-manager.sh
                    set -- "$@" -DAETHER_HINT_MANAGER target/differential/aet-030-hint-upstream/hint-jni.o "$hint"
                fi
                if [ "$aether_requested" = package-vibrator ] || [ "$aether_requested" = package-clock ]; then
                    sh tests/fixtures/system-server/build-vibrator-manager.sh
                    vibrator=target/differential/aet-030-vibrator-upstream
                    set -- "$@" -DAETHER_VIBRATOR_MANAGER "$vibrator/VibratorManagerService.o" "$vibrator/VibratorController.o"
                    while read -r digest guest start end; do
                        case "$guest" in
                            */libvibratorservice.so|*/libvibrator.so|*/android.hardware.vibrator-V2-cpp.so)
                                lib="$aether_platform_lib/${guest##*/}"
                                printf '%s  %s\n' "$digest" "$lib" | shasum -a 256 -c
                                set -- "$@" "$lib" ;;
                        esac
                    done < tests/differential/activity-vibrator-native.lock
                fi
                if [ "$aether_requested" = package-clock ]; then
                    clock=com_android_server_SystemClockTime.cpp
                    stage_pressure_source ce25ec6e328988ef6bc27e28d94162308fb411af9d0ca9a31bc07d9e4750cf5b frameworks/base "services/core/jni/$clock" "$clock"
                    helper=target/differential/art/high-heap/aosp/libnativehelper
                    "$ndk_bin/clang++" --target=aarch64-linux-android35 -std=c++20 -O2 -fPIC -c \
                        -ffixed-x18 -fno-rtti -fno-exceptions -include limits \
                        -I"$aether_work/platform-libcxx" -I"$aether_headers/include" \
                        -I"$aether_core/libutils/include" -I"$aether_core/libutils/binder/include" \
                        -I"$helper/include" -I"$helper/header_only_include" \
                        -Itarget/differential/aet-029/upstream/system-logging/liblog/include \
                        "$aether_upstream/$clock" -o "$aether_work/SystemClockTime.o"
                    set -- "$@" -DAETHER_SYSTEM_CLOCK "$aether_work/SystemClockTime.o"
                fi
            fi
            set -- "$@" -DAETHER_SUSPEND_BLOCKERS tests/fixtures/system-server/suspend_blocker.cpp
        fi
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
