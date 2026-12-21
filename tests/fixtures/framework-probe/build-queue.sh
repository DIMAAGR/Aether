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
visual=
canonical_launcher=
case "$mode" in
    binder-visual-worker) visual=worker; mode=binder-activity ;;
    system-server-canonical) canonical_launcher=1; mode=system-server ;;
esac
case "$mode" in alarm|queue|assets|binder|binder-system-server|binder-thread-pool|binder-activity|asset-manager|process|system-server|system-server-cpuset) ;; *) exit 2 ;; esac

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

if [ "$mode" != queue ]; then
    mkdir -p "$upstream/include_platform/nativehelper" "$upstream/header_only_include/nativehelper" \
        "$upstream/include/util"
    fetch libnativehelper include/nativehelper/ScopedUtfChars.h include/nativehelper/ScopedUtfChars.h 4765dc3a995d92ecc8111ab54d86a0fdd8f513e5450e2ff8ea93e3244537b292
    fetch libnativehelper include_platform/nativehelper/JNIPlatformHelp.h include_platform/nativehelper/JNIPlatformHelp.h 57ef3faa2a46d68ec7059d62d62fa4929f8884458f9e1b8889c01c60abba1c25
    fetch libnativehelper header_only_include/nativehelper/scoped_utf_chars.h header_only_include/nativehelper/scoped_utf_chars.h 14b61cedec183ed2da45bd44ddd186885916be9329e9fbbae6feff356b67a779
    fetch libnativehelper header_only_include/nativehelper/nativehelper_utils.h header_only_include/nativehelper/nativehelper_utils.h e216014aef0ba4c7c889009a75e2fbcbcc33cc6ba8c2e98af42021d51da9dc8d
fi
if [ "$mode" = assets ] || [ "$mode" = asset-manager ]; then
    fetch frameworks/base core/jni/android_content_res_ApkAssets.cpp android_content_res_ApkAssets.cpp 07b1fd4ef11d142254661ec9fe442212372f6af940753e644049163f2d8e5bf9
    fetch frameworks/base core/jni/android_content_res_ApkAssets.h android_content_res_ApkAssets.h b91f6796b7c4d2f0fb48459c0712d2fc11631ddab32d639cc4c8eda57cc02ef8
    fetch frameworks/base core/jni/android_util_StringBlock.cpp android_util_StringBlock.cpp 43f90676bae3258fab90745aadd6f508346a0653a00d21b1ad06db5bcbff57fa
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
    if [ "$mode" = asset-manager ]; then
        mkdir -p "$upstream/android_runtime"
        fetch frameworks/base core/jni/android_util_AssetManager.cpp android_util_AssetManager.cpp e06a754a4d04743a8a6306dd554862052c1786848c9fd0472fbe59e12b0183b9
        fetch frameworks/base core/jni/include/android_runtime/android_util_AssetManager.h android_runtime/android_util_AssetManager.h 3367feafe4a8e6f5713b7c06e5acd7f1cd7646d725d01b6717fb23041164596c
        fetch frameworks/base core/jni/android_util_Binder.h android_util_Binder.h 6c4e6a63e7ca429cd2c26a075efdebb662f17d018b076263b71903ef09d32c2f
        fetch frameworks/base core/jni/android_util_XmlBlock.cpp android_util_XmlBlock.cpp 61bb68be07c1e2c7da4f7c666326c9a8583f7ef5e6b33f777218d0a46660e78b
        fetch frameworks/base core/jni/com_android_internal_content_om_OverlayConfig.cpp com_android_internal_content_om_OverlayConfig.cpp 15ff9fcd936145bd4f349192a76a2930822fab7f8d72e510558e8197032c2d8b
        fetch frameworks/base core/jni/core_jni_helpers.h core_jni_helpers.h 434429b82ba1aa40153adb964e941a5a1ac394bca52437d4bf6d619749a3d98b
        fetch libnativehelper header_only_include/nativehelper/scoped_local_ref.h header_only_include/nativehelper/scoped_local_ref.h d3cfeaedca89015cc1c1f24ad5e874d4eb838985b335e8cf2378b2e9d02ae723
        fetch libnativehelper include/nativehelper/ScopedPrimitiveArray.h include/nativehelper/ScopedPrimitiveArray.h bc9823a53b83bfd1f9975ea600679e62f6cc4094279cc4c4d3d40d1b4ee5eccf
        fetch libnativehelper header_only_include/nativehelper/scoped_primitive_array.h header_only_include/nativehelper/scoped_primitive_array.h aaad3bf20fc5849efdd738f8cb0f4c7d809890e8bb0b96e86aa38af03d8ff2ce
        fetch libnativehelper include/nativehelper/ScopedStringChars.h include/nativehelper/ScopedStringChars.h 16c45e6ea42f6b7f5f98d91786d394851d011c2cc5ca63c8bf372ada7a0231ad
        fetch libnativehelper header_only_include/nativehelper/scoped_string_chars.h header_only_include/nativehelper/scoped_string_chars.h 65ffd365f6a8a0195c72a81140288201e04c0295d5c80c7b33b428ad479c9de5
        fetch frameworks/base core/jni/android_os_Trace.cpp android_os_Trace.cpp be10ed937d852c1e920ce5165ebbbc9f80b98e229f037ec9f5955d37866f46d4
        fetch frameworks/native libs/tracing_perfetto/include/tracing_perfetto.h tracing_perfetto.h 88ff41e14b212e3c0b5cb187d2daec4d2d40b6a8822f6fd41f7cfe97a7a7e528
        fetch frameworks/native libs/tracing_perfetto/include/trace_result.h trace_result.h 945d05f558ae2827d145813642df6967ea2809c4840634ffed49831ae27fe15c
        sed -e '/^#include "android_runtime\/AndroidRuntime.h"/d' \
            -e 's|^#include "core_jni_helpers.h"|#include "jni_wrappers.h"|' \
            "$upstream/android_util_AssetManager.cpp" > "$work/asset_manager.cpp"
        sed '/^#include <android_runtime\/AndroidRuntime.h>/d' \
            "$upstream/core_jni_helpers.h" > "$work/core_jni_helpers.h"
        sed 's|^#include <core_jni_helpers.h>|#include <string>\n#include "core_jni_helpers.h"|' \
            "$upstream/android_util_XmlBlock.cpp" > "$work/xml_block.cpp"
        cp "$upstream/com_android_internal_content_om_OverlayConfig.cpp" "$work/overlay_config.cpp"
        binder_library="$work/libaether_framework_binder.so"
        test "$(shasum -a 256 "$binder_library" | cut -d ' ' -f 1)" = 2979bdd6be2e83eb875f89d5fa632d7019e6c093b2d6a06f3b441ea50ab1259a
        tracing_library="$asset_libs/libtracing_perfetto.so"
        test "$(shasum -a 256 "$tracing_library" | cut -d ' ' -f 1)" = b24d5fe54078538018c4e455b6fd37f458b6805090173bc4b16bfa7900e3d7f1
        library=libaether_framework_asset_manager.so
        set -- "$@" "$work/asset_manager.cpp" "$work/xml_block.cpp" "$work/overlay_config.cpp" \
            "$upstream/android_os_Trace.cpp" \
            -DAETHER_FRAMEWORK_ASSET_MANAGER -I"$headers/frameworks-native/libs/binder/include" \
            "$binder_library" "$tracing_library"
    fi
elif [ "$mode" = binder ] || [ "$mode" = binder-system-server ] || [ "$mode" = binder-thread-pool ] || [ "$mode" = binder-activity ]; then
    fetch frameworks/base core/jni/android_util_Binder.cpp android_util_Binder.cpp 1687a2559380f18ba0bb0f53b6ffe0ffe8bdc758d5129d460e48794406c93b4c
    fetch frameworks/base core/jni/android_util_Binder.h android_util_Binder.h 6c4e6a63e7ca429cd2c26a075efdebb662f17d018b076263b71903ef09d32c2f
    fetch frameworks/base core/jni/android_os_Parcel.cpp android_os_Parcel.cpp bd3c01b26e83f119b99175c90d53dec44677e84d6f1bf1ed927b7c24fe3d3716
    fetch frameworks/base core/jni/android_os_Parcel.h android_os_Parcel.h ec873038e079f985f373e69ab61043f9c93bc86dde426579d79acf1a7752d4fb
    fetch frameworks/base core/jni/android_os_SystemClock.cpp android_os_SystemClock.cpp e123d7ec32927f6ef9d66ad43100c2803b1910fe8ff8c8b29000d8f8b2e3be96
    fetch frameworks/base core/jni/android_util_EventLog.cpp android_util_EventLog.cpp b014f633a8c9cbf69a991781c96c38ed1aaabccfaa882146b816f18ae02357e1
    fetch frameworks/base core/jni/eventlog_helper.h eventlog_helper.h f8b7c87bdbbc1cffadf7776a05d2f52c27fbbcc0ffb89fff81c9b8bfc05ed3d3
    fetch frameworks/base core/jni/android_util_Log.cpp android_util_Log.cpp f005e7b0fabc2f09c377ec8db5ab1895480a279c76202a050044ede644cc9bce
    fetch frameworks/base core/jni/android_util_Log.h android_util_Log.h 64f8948789b2ba30f3e89f28cdbbf41546717a471b9b503da94382390be73403
    fetch frameworks/base core/jni/android_os_SystemProperties.cpp android_os_SystemProperties.cpp cd9f6960541f63f70b73ab53613a33c3784ccc5c1467634afa665d88011660b2
    fetch frameworks/base core/jni/core_jni_helpers.h core_jni_helpers.h 434429b82ba1aa40153adb964e941a5a1ac394bca52437d4bf6d619749a3d98b
    fetch libnativehelper include/nativehelper/ScopedLocalRef.h include/nativehelper/ScopedLocalRef.h 4c012fc261fae161000d10aa339989f2c30c3f157d138642f13241dd23acb1da
    fetch libnativehelper include/nativehelper/ScopedPrimitiveArray.h include/nativehelper/ScopedPrimitiveArray.h bc9823a53b83bfd1f9975ea600679e62f6cc4094279cc4c4d3d40d1b4ee5eccf
    fetch libnativehelper header_only_include/nativehelper/scoped_local_ref.h header_only_include/nativehelper/scoped_local_ref.h d3cfeaedca89015cc1c1f24ad5e874d4eb838985b335e8cf2378b2e9d02ae723
    fetch libnativehelper header_only_include/nativehelper/scoped_primitive_array.h header_only_include/nativehelper/scoped_primitive_array.h aaad3bf20fc5849efdd738f8cb0f4c7d809890e8bb0b96e86aa38af03d8ff2ce
    archive="$upstream/hwbinder-headers.tar.gz"
    if [ ! -s "$archive" ]; then
        curl -fsSL "https://android.googlesource.com/platform/system/libhwbinder/+archive/android-15.0.0_r1/include/hwbinder.tar.gz" -o "$archive"
    fi
    # Gitiles r1, tree 10dc626946879f7084d0eb836bfd2399d73f7268 (ten verified blobs).
    case "$(shasum -a 256 "$archive" | cut -d ' ' -f 1)" in
        ffc4863773d63f09df53963da9f7f88c2e0920b695e8c68372d1f16e55770af4|\
        529531bb9c9b9bc87971c2431fa5673ff89baeca3986c93e9499fd6725e9c70f) ;;
        *) echo 'unexpected hwbinder archive' >&2; exit 1 ;;
    esac
    mkdir -p "$base/hwbinder"
    tar -xzf "$archive" -C "$base/hwbinder"
    native_repo="$headers/frameworks-native"
    test "$(git -C "$native_repo" rev-parse HEAD)" = f7274fca5e36082674740bc6c976f73c4578d009
    test -z "$(git -C "$native_repo" status --porcelain --untracked-files=no)"
    git -C "$native_repo" archive --format=tar HEAD libs/binderthreadstate/include > "$base/binderthreadstate.tar"
    tar -xf "$base/binderthreadstate.tar" -C "$base"
    # Keep generated sources private, including when the staged inputs are immutable.
    generated="$base/generated"
    mkdir "$generated"
    sed '/^#include <android_runtime\/AndroidRuntime.h>/d' \
        "$upstream/core_jni_helpers.h" > "$generated/core_jni_helpers.h"
    cp "$upstream/android_os_SystemProperties.cpp" "$generated/android_os_SystemProperties.cpp"
    sed 's|^#include "core_jni_helpers.h"|#include <string>\n#include "core_jni_helpers.h"|' \
        "$upstream/android_util_EventLog.cpp" > "$generated/android_util_EventLog.cpp"
    cp "$upstream/eventlog_helper.h" "$generated/eventlog_helper.h"
    for source_file in android_util_Binder android_os_Parcel android_os_SystemClock android_util_Log; do
        sed -e '/^#include <android_runtime\/AndroidRuntime.h>/d' \
            -e 's|^#include "core_jni_helpers.h"|#include <type_traits>\n#include "register_binder.h"\n#include "jni_wrappers.h"\n#include <nativehelper/JNIPlatformHelp.h>|' \
            -e 's/AndroidRuntime::getJNIEnv()/android::binderFrameworkEnv()/g' \
            "$upstream/$source_file.cpp" > "$generated/$source_file.cpp"
    done
    binder_libs=${2:?path to the staged framework libraries}
    test "$(shasum -a 256 "$binder_libs/libhidlbase.so" | cut -d ' ' -f 1)" = 3749b3a70dd373017203027a7b84fd61001dc9a19cc3e14682d139720ee29802
    for dependency in libbase.so libcutils.so libbinder.so; do
        file="/system/lib64/$dependency"
        pin=$(awk -v file="$file" '$2 == file { print $1 }' tests/differential/art.lock)
        test "$(shasum -a 256 "$inputs$file" | cut -d ' ' -f 1)" = "$pin"
    done
    library=libaether_framework_binder.so
    register_binder=tests/fixtures/framework-probe/register_binder.cpp
    if [ "$mode" = binder-thread-pool ] || [ "$mode" = binder-activity ]; then
        register_binder=tests/fixtures/framework-probe/register_thread_pool.cpp
    fi
    set -- "$generated/android_util_Binder.cpp" "$generated/android_os_Parcel.cpp" "$generated/android_os_SystemClock.cpp" \
        "$generated/android_util_Log.cpp" "$generated/android_util_EventLog.cpp" "$generated/android_os_SystemProperties.cpp" \
        "$register_binder" \
        -I"$base" -I"$base/libs/binderthreadstate/include" \
        -I"$native_repo/libs/binder/include" -I"$upstream/include_platform" -I"$upstream/header_only_include" \
        -Itests/fixtures/framework-probe "$binder_libs/libhidlbase.so" \
        "$inputs/system/lib64/libbinder.so" "$inputs/system/lib64/libbase.so" "$inputs/system/lib64/libcutils.so"
    if [ "$mode" != binder ]; then
        fetch frameworks/base core/jni/android_os_ServiceManager.cpp android_os_ServiceManager.cpp 81051e20fa6d0328045ec161d9e35af4f7f2b063970396105a20d6657d5ed825
        sed -e 's|^#include "core_jni_helpers.h"|#include "jni_wrappers.h"|' \
            "$upstream/android_os_ServiceManager.cpp" > "$generated/android_os_ServiceManager.cpp"
        set -- "$@" -DAETHER_SYSTEM_SERVER_SERVICE_MANAGER "$generated/android_os_ServiceManager.cpp"
        library_output=libaether_system_server_binder.so
        if [ "$mode" = binder-thread-pool ] || [ "$mode" = binder-activity ]; then
            library_output=libaether_system_server_binder_pool.so
            if [ "$mode" = binder-activity ]; then
                library_output=libaether_activity_binder_pool.so
                test "$(shasum -a 256 "$binder_libs/libhwui.so" | cut -d ' ' -f 1)" = e166a4efe521d3a1f3d351ad8c5a2b6496bb97695924cfb65f1aca40959fbe96
                test "$(shasum -a 256 "$binder_libs/libandroid_runtime.so" | cut -d ' ' -f 1)" = 92d438da7bf79d8a4c4bdf2088e6edd8a42db44cf50cc77afbfb752028f82afe
                set -- "$@" -DAETHER_ACTIVITY "$binder_libs/libandroid_runtime.so" "$binder_libs/libhwui.so"
            fi
            if [ -n "$visual" ]; then
                library_output="libaether_visual_${visual}.so"
                test "$(shasum -a 256 "$binder_libs/libandroid_runtime.so" | cut -d ' ' -f 1)" = 92d438da7bf79d8a4c4bdf2088e6edd8a42db44cf50cc77afbfb752028f82afe
                set -- "$@" -DAETHER_VISUAL "$binder_libs/libandroid_runtime.so"
            fi
            fetch frameworks/base core/jni/AndroidRuntime.cpp AndroidRuntime.cpp 8afdfcaf65fe556219a5a4e05468ea7b8329961b9afc0ecbbc6e0deda3a88ade
            # The functions AndroidRuntime gives libutils, with our own JavaVM.
            sed -n \
                -e '1,/^[[:space:]]*\*\//p' \
                -e '/^static int javaAttachThread(/,/^}/p' \
                -e '/^static int javaDetachThread(/,/^}/p' \
                -e '/^\/\*static\*\/ int AndroidRuntime::javaThreadShell(/,/^}/p' \
                -e '/^\/\*static\*\/ int AndroidRuntime::javaCreateThreadEtc(/,/^}/p' \
                "$upstream/AndroidRuntime.cpp" |
                sed -e 's/AndroidRuntime:://g' -e 's|^/\*static\*/ int|static int|' > "$generated/runtime_threads.inc"
            set -- "$@" -I"$generated"
        fi
    fi
    if [ "$mode" = binder-system-server ]; then
        # ADR 080 (AET-156): this laboratory SystemServer loads the pinned
        # libandroid_runtime.so, so it uses the production canonical
        # integration source without a thread pool. The production roles are
        # built by src/subsystems/android/runtime/native/build.sh. The copied
        # modes stay pinned only as A/B and reversal controls.
        runtime="$binder_libs/libandroid_runtime.so"
        test "$(shasum -a 256 "$runtime" | cut -d ' ' -f 1)" = 92d438da7bf79d8a4c4bdf2088e6edd8a42db44cf50cc77afbfb752028f82afe
        set -- src/subsystems/android/runtime/native/runtime.cpp -DAETHER_LEGACY_SERVERS_JNI -Isrc/subsystems/android/runtime/native \
            -I"$base" -I"$base/libs/binderthreadstate/include" -I"$native_repo/libs/binder/include" \
            "$runtime" "$inputs/system/lib64/libbinder.so" "$inputs/system/lib64/libbase.so" \
            "$inputs/system/lib64/libcutils.so"
        library_output=libaether_runtime_server_direct.so
    fi
elif [ "$mode" = alarm ]; then
    library=libalarm_jni.so
    library_output=libaether_alarm_session.so
    source=com_android_server_alarm_AlarmManagerService.cpp
    fetch frameworks/base "apex/jobscheduler/service/jni/$source" "$source" ebf42be1f2ab2fcccfbcee0438788a153c6c512fcc3a20974487991eb66b6408
    # Keep the alarm slots, clock domains and original failure path. When
    # CAP_WAKE_ALARM is denied, deliver during execution or upon resume.
    sed -e '/fds\[i\] = timerfd_create(android_alarm_to_clockid\[i\], TFD_NONBLOCK);/a\
        const clockid_t requested = android_alarm_to_clockid[i];\
        if (fds[i] < 0 && errno == EPERM &&\
                (requested == CLOCK_REALTIME_ALARM || requested == CLOCK_BOOTTIME_ALARM)) {\
            log_timerfd_create_error(requested);\
            fds[i] = timerfd_create(requested == CLOCK_REALTIME_ALARM ? CLOCK_REALTIME : CLOCK_BOOTTIME, TFD_NONBLOCK);\
        }
' -e 's/event.events = EPOLLIN | EPOLLWAKEUP;/event.events = EPOLLIN;/' "$upstream/$source" > "$work/alarm_session.cpp"
    set -- "$work/alarm_session.cpp" tests/fixtures/framework-probe/register_alarm.cpp
elif [ "$mode" = process ] || [ "$mode" = system-server ] || [ "$mode" = system-server-cpuset ]; then
    library=libaether_framework_process.so
    set -- tests/fixtures/framework-probe/register_process.cpp \
        "$headers/system-core/libutils/binder/Unicode.cpp" -Wl,--as-needed
    if [ "$mode" != process ]; then
        library=libaether_system_server_process.so
        fetch frameworks/base core/jni/android_util_Process.cpp android_util_Process.cpp 0b97cdd22d8c38cd3f707b122235a3c645d72254d76cb4867ef89b957e0ce9c5
        fetch system/core libprocessgroup/include/processgroup/sched_policy.h sched_policy.h 69024cd1b355840d715f8c6bb636b027079a0e7130ebfa6131d5cf42b8b992e0
        # Keep Android's JNI argument validation and exception mapping. Replace
        # the operation that normally writes Android cgroup memberships.
        sed -n \
            -e '1,/^[[:space:]]*\*\//p' \
            -e '/^#define GUARD_THREAD_PRIORITY /p' \
            -e '/^static void signalExceptionForError(/,/^}/p' \
            -e '/^static void signalExceptionForPriorityError(/,/^}/p' \
            -e '/^static void signalExceptionForGroupError(/,/^}/p' \
            -e '/^static void android_os_Process_setCanSelfBackground(/,/^}/p' \
            -e '/^void android_os_Process_setThreadPriority(/,/^}/p' \
            -e '/^void android_os_Process_setCallingThreadPriority(/,/^}/p' \
            -e '/^jint android_os_Process_getThreadPriority(/,/^}/p' \
            -e '/^static bool verifyGroup(/,/^}/p' \
            -e '/^void android_os_Process_setThreadGroup(/,/^}/p' \
            "$upstream/android_util_Process.cpp" | sed \
            -e 's/int res = SetTaskProfiles(tid, {get_sched_policy_profile_name((SchedPolicy)grp)}, true) ? 0 : -1;/long res = syscall(SYS_prctl, AETHER_SET_THREAD_GROUP, tid, grp, 0, 0);/' \
            -e 's/signalExceptionForGroupError(env, -res, tid);/signalExceptionForGroupError(env, errno, tid);/' \
            > "$work/process_priority.inc"
        if [ "$mode" = system-server-cpuset ]; then
            library_output=libaether_system_server_process_cpuset.so
            sed -n '/^void android_os_Process_setThreadGroupAndCpuset(/,/^}/p' "$upstream/android_util_Process.cpp" |
                sed -e 's/int res = SetTaskProfiles(tid, {get_cpuset_policy_profile_name((SchedPolicy)grp)}, true) ? 0 : -1;/long res = syscall(SYS_prctl, AETHER_SET_THREAD_CPUSET, tid, grp, 0, 0);/' \
                    -e 's/signalExceptionForGroupError(env, -res, tid);/signalExceptionForGroupError(env, errno, tid);/' \
                >> "$work/process_priority.inc"
            set -- "$@" -DAETHER_SYSTEM_SERVER_CPUSET
        fi
        sed -n -e '1,/^[[:space:]]*\*\//p' -e '/^int androidSetThreadPriority(/,/^}/p' \
            "$headers/system-core/libutils/Threads.cpp" > "$work/process_priority_backend.inc"
        set -- "$@" -DAETHER_SYSTEM_SERVER_PRIORITY -I"$work" -I"$upstream/include_platform"
    fi
else
    library=libaether_framework_queue.so
    set -- "$work/message_queue.cpp" tests/fixtures/framework-probe/register_queue.cpp
fi

if [ "$mode" = binder ]; then
    # The generated source name is used by the guest's native diagnostic
    # strings. Preserve the original stable name across private scratch builds.
    set -- "$@" "-ffile-prefix-map=$generated=$work"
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
    -o "$work/${library_output:-$library}"
shasum -a 256 "$work/${library_output:-$library}"

if [ "$mode" = process ] || [ "$mode" = system-server ]; then
    launcher=aether-framework-launch
    if [ "$mode" = system-server ]; then
        launcher=aether-system-server-launch
    fi
    toolchain=target/differential/art/high-heap/aosp
    art="$toolchain/art"
    nativehelper="$toolchain/libnativehelper"
    # A selective ART export contains only the two translation inputs.
    # Verify both against android-15.0.0_r1 even for a full checkout.
    if revision=$(git -C "$art" rev-parse --verify HEAD 2>/dev/null); then
        test "$revision" = 6b5169a80473edff9d9fdd6a4bfa299f9c798e63
    fi
    test "$(shasum -a 256 "$art/libartbase/base/fast_exit.h" | cut -d ' ' -f 1)" = d1c1322ee09349c03e1ee620004dc14729e915514462e8a61ffc6133fd9aec8d
    test "$(shasum -a 256 "$art/dalvikvm/dalvikvm.cc" | cut -d ' ' -f 1)" = b685e53f81650df930723193f74e125747801216160fdd527eedb3bb1191a52f
    mkdir -p "$base/art/base"
    sed -e 's|^#include <base/macros.h>|#include <unistd.h>|' \
        -e 's/NO_RETURN inline/[[noreturn]] inline/' \
        "$art/libartbase/base/fast_exit.h" > "$base/art/base/fast_exit.h"
    sed \
        -e '/^namespace art {/i\
extern "C" bool aether_register_process(JNIEnv*);\
' \
        -e '/^  int rc = InvokeMain/i\
  if (!aether_register_process(env)) {\
    env->ExceptionDescribe();\
    vm->DestroyJavaVM();\
    return EXIT_FAILURE;\
  }\
' \
        -e '/^int main(int argc, char\*\* argv) {/i\
extern "C" bool aether_capture_launch_arguments(int, char* const[]);\
' \
        -e '/^int main(int argc, char\*\* argv) {/a\
  if (!aether_capture_launch_arguments(argc, argv)) {\
    fprintf(stderr, "Invalid activity launch argument block\\n");\
    return EXIT_FAILURE;\
  }\
' \
        "$art/dalvikvm/dalvikvm.cc" > "$work/activity_launch.cpp"
    launcher_source="$work/activity_launch.cpp"
    if [ -n "$canonical_launcher" ]; then
        launcher=aether-system-server-launch-canonical
        launcher_source="$work/activity_launch_canonical.cpp"
        sed \
            -e '/^namespace art {/i\
#include "canonical_launch.h"\
' \
            -e '/^  if (!aether_register_process(env)) {/i\
  if (!aetherLoadCanonicalRuntime(env, argc - arg_idx, &argv[arg_idx])) {\
    env->ExceptionDescribe();\
    vm->DestroyJavaVM();\
    return EXIT_FAILURE;\
  }\
' \
            "$work/activity_launch.cpp" > "$launcher_source"
    fi
    "$ndk_bin/clang++" --target=aarch64-linux-android35 -std=c++20 -O2 -fPIE -pie \
        -ffixed-x18 -fno-rtti -fno-exceptions -nostdlib++ -DNDEBUG \
        -I"$work/platform-libcxx" -I"$base/art" -I"$nativehelper/include" \
        -Isrc/subsystems/android/runtime/native \
        -I"$nativehelper/include_platform" -I"$nativehelper/header_only_include" \
        -Wl,-z,defs,-z,now,-z,max-page-size=16384,--build-id=sha1 \
        "$launcher_source" "$work/$library" \
        "$inputs/system/lib64/libc++.so" "$inputs/apex/com.android.art/lib64/libnativehelper.so" \
        -o "$work/$launcher"
    shasum -a 256 "$work/$launcher"
fi

if [ "$mode" = assets ]; then
    "$ndk_bin/clang" --target=aarch64-linux-android35 -O2 -fPIC -shared \
        -ffixed-x18 -Wall -Wextra -Werror \
        -Wl,-z,defs,-z,now,-z,max-page-size=16384,--build-id=sha1 -Wl,-soname,libincfs.so \
        tests/fixtures/framework-probe/incfs_file_profile.c -o "$work/libaether_incfs_file_profile.so"
    shasum -a 256 "$work/libaether_incfs_file_profile.so"
fi
