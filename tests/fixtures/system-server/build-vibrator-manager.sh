#!/bin/sh
set -eu
cd "$(dirname "$0")/../../.."
. tests/fixtures/ndk.sh

out=target/differential/aet-030-vibrator-upstream
work=target/differential/aet-030/native-server
power=target/differential/aet-030-hint-upstream
native=target/differential/aet-029/upstream/frameworks-native
core=target/differential/aet-029/upstream/system-core
framework=target/differential/framework-probe
helper=target/differential/art/high-heap/aosp/libnativehelper
tag=android-15.0.0_r1
aosp=https://android.googlesource.com/platform
vndk="$aosp/prebuilts/vndk/v30/+/68f677b4f959ebacdc4a4bc0d16d302b6c9de4d9/arm64/include/out/soong/.intermediates"
frozen="$aosp/hardware/interfaces/+/$tag/vibrator/aidl/aidl_api/android.hardware.vibrator/2"

while read -r digest relative; do
    case "$digest" in ''|'#'*) continue ;; esac
    case "$relative" in
        aidl/*) source="$frozen/${relative#aidl/}" ;;
        vibrator.hash) source="$frozen/.hash" ;;
        hidl/android/hardware/vibrator/*)
            header=${relative#hidl/}
            version=${header#android/hardware/vibrator/}
            version=${version%%/*}
            source="$vndk/hardware/interfaces/vibrator/$version/android.hardware.vibrator@${version}_genc++_headers/gen/$header" ;;
        com_android_server_vibrator_*) source="$aosp/frameworks/base/+/$tag/services/core/jni/$relative" ;;
        *) echo "unknown VibratorManager source: $relative" >&2; exit 1 ;;
    esac
    destination="$out/$relative"
    if [ ! -s "$destination" ]; then
        mkdir -p "$(dirname "$destination")"
        curl -fsSL --max-time 30 "$source?format=TEXT" -o "$destination.b64"
        base64 -D -i "$destination.b64" -o "$destination"
    fi
    printf '%s  %s\n' "$digest" "$destination" | shasum -a 256 -c
done < tests/fixtures/system-server/vibrator-manager-sources.lock

mkdir -p "$out/include" "$out/gen"
"$sdk_root/build-tools/35.0.0/aidl" --lang=cpp --structured --stability=vintf --version=2 \
    --hash="$(tail -n 1 "$out/vibrator.hash")" -I "$out/aidl" -o "$out/gen" -h "$out/include" \
    "$out/aidl/android/hardware/vibrator/"*.aidl

for unit in VibratorManagerService VibratorController; do
    src="$out/com_android_server_vibrator_$unit.cpp"
    # Neither unit uses AndroidRuntime. The shared framework JNI helpers keep
    # the original attachment and detachment of callback threads.
    sed '/^#include "android_runtime\/AndroidRuntime.h"$/d' "$src" > "$out/$unit.cpp"
    "$ndk_bin/clang++" --target=aarch64-linux-android35 -std=c++20 -O2 -fPIC -c \
        -include string -ffixed-x18 -fno-rtti -fno-exceptions \
        -I"$work/platform-libcxx" -I"$out/include" -I"$out/hidl" -I"$framework" -I"$framework/upstream" \
        -I"$power/libbase/include" -I"$native/include" -I"$native/libs/binder/include" -I"$native/libs/binder/ndk/include_cpp" \
        -I"$native/services/vibratorservice/include" \
        -I"$core/libutils/include" -I"$core/libutils/binder/include" -I"$core/libcutils/include" \
        -I"$work/hwbinder-headers" -I"$work/power-stats-headers" \
        -I"$helper/include" -I"$helper/include_platform" -I"$helper/header_only_include" -I"$framework/upstream/include" \
        -Itarget/differential/aet-029/upstream/system-logging/liblog/include \
        "$out/$unit.cpp" -o "$out/$unit.o"
done
