#!/bin/sh
set -eu
cd "$(dirname "$0")/../../.."
[ "$#" -ge 1 ] && [ "$#" -le 2 ] || { echo "usage: $0 HEADER_DIRECTORY" >&2; exit 2; }
google=https://android.googlesource.com/platform
vndk="$google/prebuilts/vndk/v30/+/68f677b4f959ebacdc4a4bc0d16d302b6c9de4d9/arm64/include/out/soong/.intermediates"
tag=refs/tags/android-15.0.0_r1
while read -r digest group path; do
    case "$digest" in ''|'#'*) continue ;; esac
    case "$group" in
        power) source="$vndk/hardware/interfaces/power/1.0/android.hardware.power@1.0_genc++_headers/gen" ;;
        stats) source="$vndk/hardware/interfaces/power/stats/1.0/android.hardware.power.stats@1.0_genc++_headers/gen" ;;
        base) source="$vndk/system/libhidl/transport/base/1.0/android.hidl.base@1.0_genc++_headers/gen" ;;
        manager) source="$vndk/system/libhidl/transport/manager/1.0/android.hidl.manager@1.0_genc++_headers/gen" ;;
        hidl) source="$google/system/libhidl/+/$tag/base/include" ;;
        transport) source="$google/system/libhidl/+/$tag/transport/include" ;;
        hwbinder) source="$google/system/libhwbinder/+/$tag/include" ;;
        light) source="$vndk/hardware/interfaces/light/2.0/android.hardware.light@2.0_genc++_headers/gen" ;;
        fmq) source="$google/system/libfmq/+/$tag/base" ;;
        *) exit 2 ;;
    esac
    file="$1/$path"
    if [ ! -s "$file" ]; then
        mkdir -p "$(dirname "$file")"
        curl -fsSL --max-time 30 "$source/$path?format=TEXT" -o "$file.b64"
        base64 -D -i "$file.b64" -o "$file"
    fi
    printf '%s  %s\n' "$digest" "$file" | shasum -a 256 -c
done < "${2:-tests/fixtures/system-server/power-stats-headers.lock}"
