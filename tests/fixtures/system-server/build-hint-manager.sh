#!/bin/sh
set -eu
cd "$(dirname "$0")/../../.."
. tests/fixtures/ndk.sh

out=target/differential/aet-030-hint-upstream
work=target/differential/aet-030/native-server
native=target/differential/aet-029/upstream/frameworks-native
core=target/differential/aet-029/upstream/system-core
framework=target/differential/framework-probe/upstream
tag=android-15.0.0_r1
aosp=https://android.googlesource.com/platform
vndk="$aosp/prebuilts/vndk/v30/+/68f677b4f959ebacdc4a4bc0d16d302b6c9de4d9/arm64/include/out/soong/.intermediates"
jni=com_android_server_hint_HintManagerService.cpp

stage() {
    destination="$out/$1"
    if [ ! -s "$destination" ]; then
        mkdir -p "$(dirname "$destination")"
        curl -fsSL --max-time 30 "$2?format=TEXT" -o "$destination.b64"
        base64 -D -i "$destination.b64" -o "$destination"
    fi
    printf '%s  %s\n' "$digest" "$destination" | shasum -a 256 -c
}

while read -r digest local_path source_path; do
    case "$digest" in ''|'#'*) continue ;; esac
    case "$local_path" in
        aidl/android/hardware/power/*|power.hash)
            prefix=power/aidl/aidl_api/android.hardware.power/5 ;;
        aidl/android/hardware/common/fmq/*|fmq.hash)
            prefix=common/fmq/aidl/aidl_api/android.hardware.common.fmq/1 ;;
        aidl/android/hardware/common/*|common.hash)
            prefix=common/aidl/aidl_api/android.hardware.common/2 ;;
        hidl/android/hardware/power/*)
            relative=${local_path#hidl/}
            version=${relative#android/hardware/power/}
            version=${version%%/*}
            stage "$local_path" "$vndk/hardware/interfaces/power/$version/android.hardware.power@${version}_genc++_headers/gen/$relative"
            continue ;;
        frameworks/base)
            stage "$jni" "$aosp/$local_path/+/$tag/$source_path"
            continue ;;
        *) echo "unknown HintManager source: $local_path" >&2; exit 1 ;;
    esac
    case "$local_path" in
        *.hash) relative=.hash ;;
        *) relative=${local_path#aidl/} ;;
    esac
    stage "$local_path" "$aosp/hardware/interfaces/+/$tag/$prefix/$relative"
done < tests/fixtures/system-server/hint-manager-sources.lock

generate() {
    "$sdk_root/build-tools/35.0.0/aidl" --lang=ndk --structured --stability=vintf --version="$2" \
        --hash="$(tail -n 1 "$out/$3.hash")" -I "$out/aidl" \
        -o "$out/gen" -h "$out/include" "$out/aidl/android/hardware/$1/"*.aidl
}
mkdir -p "$out/gen" "$out/include" "$out/libbase"
libbase=target/differential/art/high-heap/aosp/libbase-pin.tar.gz
digest=$(awk '$1 == "libbase" { print $4 }' tests/fixtures/dex-probe/art_high_heap/sources.lock)
printf '%s  %s\n' "$digest" "$libbase" | shasum -a 256 -c
tar -xzf "$libbase" -C "$out/libbase" include
generate common 2 common
generate common/fmq 1 fmq
generate power 5 power

# The translation unit does not use IHintManager. The AIDL for its lower
# boundary is generated above, and the implementation comes from libpowermanager.
sed '/^#include <aidl\/android\/os\/IHintManager.h>$/d' "$out/$jni" > "$out/hint-jni.cpp"
helper=target/differential/art/high-heap/aosp/libnativehelper
"$ndk_bin/clang++" --target=aarch64-linux-android35 -std=c++20 -O2 -fPIC -c \
    -ffixed-x18 -fno-rtti -fno-exceptions \
    -I"$work/platform-libcxx" -I"$out/include" -I"$out/hidl" \
    -I"$out/libbase/include" -I"$native/include" -I"$native/libs/binder/include" \
    -I"$native/libs/binder/ndk/include_cpp" -I"$native/libs/binder/ndk/include_platform" \
    -I"$core/libutils/include" -I"$core/libutils/binder/include" -I"$core/libcutils/include" \
    -I"$core/libvendorsupport/include_llndk" \
    -I"$work/power-hal-headers" -I"$work/hwbinder-headers" -I"$helper/include" \
    -I"$helper/header_only_include" -I"$framework/include" -I"$work/power-stats-headers" \
    -Itarget/differential/aet-029/upstream/system-logging/liblog/include \
    "$out/hint-jni.cpp" -o "$out/hint-jni.o"
