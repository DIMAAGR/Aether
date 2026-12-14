#!/bin/sh
# Stage upstream inputs without changing the locked Android reference.
set -eu
cd "$(dirname "$0")/../.."
[ "$#" -eq 1 ] || { echo "usage: $0 NEW_OUTPUT_DIRECTORY" >&2; exit 2; }
out=$1
mkdir "$out"
tests/differential/reference.sh check
serial=$(tests/differential/reference.sh serial)
sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}
adb="$sdk/platform-tools/adb"
"$adb" -s "$serial" shell "test -d /system/bin"
mkdir -p "$out/directories/system/bin"
"$adb" -s "$serial" shell /system/bin/linker64 --list /system/bin/app_process64 \
    > "$out/reference-linker.stdout" 2> "$out/reference-linker.stderr"
"$adb" -s "$serial" shell "printenv BOOTCLASSPATH SYSTEMSERVERCLASSPATH" > "$out/classpaths.txt"
fetch() {
    path=$1
    pin=${2:-}
    name=${3:-$(basename "$path")}
    before=$("$adb" -s "$serial" shell sha256sum "$path" | cut -d" " -f1)
    "$adb" -s "$serial" pull "$path" "$out/$name"
    host=$(shasum -a 256 "$out/$name" | cut -d" " -f1)
    after=$("$adb" -s "$serial" shell sha256sum "$path" | cut -d" " -f1)
    [ "$before" = "$host" ] && [ "$after" = "$host" ] &&
        { [ -z "$pin" ] || [ "$pin" = "$host" ]; } || {
        echo "reference asset changed: $path" >&2
        exit 1
    }
    printf "%s  %s\n" "$host" "$path" >> "$out/input.sha256"
}
for path in /system/bin/app_process64 \
            /linkerconfig/ld.config.txt \
            /system/framework/framework.jar \
            /system/framework/framework-res.apk \
            /system/framework/services.jar; do
    fetch "$path"
done
while read -r digest path _start _end; do
    case "$digest" in ''|'#'*) continue ;; esac
    fetch "$path" "$digest" </dev/null
done < tests/differential/activity-runtime-native.lock
fetch /system/lib64/android.os.flags-aconfig-cc-host.so 22366a227e035d8334eb6de725441d01f6849c632c10ab8d9d973b693d749c1c
fetch /system/lib64/libaconfig_storage_read_api_cc.so 701f167d92e0dc39e6db91ee613f5279b8d3331946797df8a8ab990596a93d8d
fetch /apex/com.android.conscrypt/javalib/conscrypt.jar c498f63443a847805325ff5bdf7f13afb8fc01c089e0c555db5586d471e5d54c
fetch /apex/com.android.conscrypt/lib64/libjavacrypto.so 1413f4f88202dd7d5492d4ed570e8d21ea271624393e4087ef2068de9a57b503
fetch /apex/com.android.conscrypt/lib64/libcrypto.so 654113409f07ae7001fa7ded248282e424b11d6068ba08cd4255d141717405f3 conscrypt-libcrypto.so
fetch /apex/com.android.conscrypt/lib64/libssl.so d8a2b5e2a39235ed5fc2c72268d2f9cc065ad14ccbe7dabe5b0ffa9087cf28e9
while read -r digest path; do
    fetch "$path" "$digest" </dev/null
done < tests/differential/activity-mainline.lock
while read -r digest path _start _end; do
    fetch "$path" "$digest" </dev/null
done < tests/differential/activity-system-server-native.lock
fetch /dev/__properties__/u:object_r:build_vendor_prop:s0 ad2230d3173964bfca84b7006984b4021bfdeed77cdabbd3bb31b9ee2673989a build_vendor_prop
fetch /dev/__properties__/u:object_r:exported_pm_prop:s0 3806f0dbc75dfc6813579a9e0bd99153dd47957df32fc8d37d9eea9bb0e49b7d exported_pm_prop
fetch /dev/__properties__/u:object_r:fingerprint_prop:s0 544a37b93aea215d563c785f289ee23ba3f56b577fb652bb7335f4f4cbbbc2a6 fingerprint_prop
while read -r digest path; do
    case "$digest" in -|'') continue ;; esac
    if [ -f "$out/$(basename "$path")" ]; then
        test "$(shasum -a 256 "$out/$(basename "$path")" | cut -d" " -f1)" = "$digest"
    else
        fetch "$path" "$digest" </dev/null
    fi
done < tests/differential/activity-system-server-classpath.lock
fetch /system/lib64/service.incremental.so f685dd87a27078b3c4e6a6e6e96e274fa77647697ae880ad38dbc7cd80958fee service.incremental.so
fetch /system/lib64/libandroid_servers.so 88d06f6a8ed0b2c50f835de7ecabf4f7a5832c8e9868cd5a597fd61b4b18b810 libandroid_servers-reference.so
fetch /system/lib64/android.hardware.power.stats@1.0.so 293567567cb8bc443176958c6e63a42a203ea962f609b27c22f17b9840e9d926
while read -r digest path _start _end; do
    fetch "$path" "$digest" </dev/null
done < tests/differential/activity-istats-native.lock
sh tests/differential/package-policy.sh "$out"
fetch /apex/com.android.permission/javalib/service-permission.jar 08631e5881cb1e1c9794248af88d6acb002de82a4498553b3b1337fb2d6e8057
fetch /apex/com.android.configinfrastructure/javalib/service-configinfrastructure.jar 00c4f39b753c60b2b1ed7804cb4cc9461742d3e03962deb693df567235060cfd
fetch /linkerconfig/apex.libraries.config.txt d37921d804080ae5111f77bd82bd900ccef86ad632533bea90ea1d3fb666bd5a
while read -r digest path; do
    case "$path" in
        */libframework-connectivity-jni.so|*/libframework-connectivity-tiramisu-jni.so|*/libservice-connectivity.so|*/libnetworkstats.so|*/libandroid_net_connectivity_com_android_net_module_util_jni.so) fetch "$path" "$digest" </dev/null ;;
        *) [ "$("$adb" -s "$serial" shell sha256sum "$path" </dev/null | cut -d" " -f1)" = "$digest" ] || exit 1 ;;
    esac
done < tests/differential/activity-connectivity-native.lock
fetch /apex/com.android.appsearch/javalib/service-appsearch.jar f2512f6a0ddcb804fee1879e4547b9b89e843dbd1d42b5b12a393af15477d4f2
fetch /apex/com.android.healthfitness/javalib/service-healthfitness.jar 87b5e4c4410fce264801d631b4558f233549b3925abafc779d6b2f8e0c6ffc8e
fetch /apex/com.android.media/javalib/service-media-s.jar de29d58225d63fd685b7d63e52244b5bde9fc2a89ed664e2f37ec39fd6984742
fetch /apex/com.android.ondevicepersonalization/javalib/service-ondevicepersonalization.jar 171d46a77ec22cd6306c8ba683054c1d854df8e133e542a49eb09d9660ab15d8
fetch /apex/com.android.os.statsd/javalib/service-statsd.jar 0e52ebf4eead53242813adb94bb80c462b719f3c83fb8d38a50d7156e3856b6f
fetch /apex/com.android.profiling/javalib/service-profiling.jar ecb7fa2ca1937af21439bc67c03a04b0a850d0d114380355a3db0691279363ce
fetch /apex/com.android.scheduling/javalib/service-scheduling.jar 47dc586e72732a89ffe178ae392b2349c63b2ffd2231468ee77dbfdd7078fdf7
fetch /apex/com.android.tethering/javalib/service-connectivity.jar 8b3c8273f3ee72fec006e1a6c1bc84336930a47cc282dd1fe281f98fa535283f
fetch /apex/com.android.art/javalib/service-art.jar c22380b6666d6b1eaea44ab086b107fb827eaa91f578142221f5c8e607d768be
while read -r digest path _start _end; do
    fetch "$path" "$digest" </dev/null
done < tests/differential/activity-memtrack-native.lock
while read -r digest path _start _end; do
    fetch "$path" "$digest" </dev/null
done < tests/differential/activity-power-init-native.lock
while read -r digest path _start _end; do
    fetch "$path" "$digest" </dev/null
done < tests/differential/activity-package-settings-native.lock
while read -r digest path _start _end; do
    fetch "$path" "$digest" </dev/null
done < tests/differential/activity-memory-pressure-native.lock
while read -r digest path; do
    fetch "$path" "$digest" </dev/null
done < tests/differential/activity-icu-zoneinfo.lock

for manifest in tests/differential/activity-hint-manager-native.lock \
    tests/differential/activity-vibrator-native.lock tests/differential/activity-alarm-native.lock; do
    while read -r digest path _start _end; do
        if [ -f "$out/$(basename "$path")" ]; then
            test "$(shasum -a 256 "$out/$(basename "$path")" | cut -d" " -f1)" = "$digest"
        else
            fetch "$path" "$digest" </dev/null
        fi
    done < "$manifest"
done
