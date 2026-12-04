#!/bin/sh
# Executa os controles do ART original no emulador de referência.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}
adb_bin="$sdk/platform-tools/adb"
fixture="$root/tests/fixtures/dex-probe"
output="$root/target/differential/art/reference"
guest=/data/local/tmp/aether-diff
bootclasspath=/apex/com.android.art/javalib/core-oj.jar
for name in core-libart okhttp bouncycastle apache-xml; do
    bootclasspath="$bootclasspath:/apex/com.android.art/javalib/$name.jar"
done
bootclasspath="$bootclasspath:/apex/com.android.i18n/javalib/core-icu4j.jar"

case "$#:${1:-}" in
    0:) selected="return throw" ;;
    1:return|1:throw) selected=$1 ;;
    *) echo "uso: $0 [return|throw]" >&2; exit 2 ;;
esac

"$here/reference.sh" check
serial=$("$here/reference.sh" serial)
adb() { "$adb_bin" -s "$serial" "$@"; }

"$fixture/build.sh"
"$fixture/verify.sh"
mkdir -p "$output"
adb shell "mkdir -p '$guest/art-root/etc'"
adb push "$fixture/build/classes.dex" "$guest/m03-probe.dex"
adb push "$fixture/public.libraries.txt" "$guest/art-root/etc/public.libraries.txt"

check_hash() {
    local_file=$1
    guest_file=$2
    host_hash=$(shasum -a 256 "$local_file")
    remote_hash=$(adb shell "sha256sum '$guest_file'")
    if [ "${host_hash%% *}" != "${remote_hash%% *}" ]; then
        echo "erro: SHA-256 divergente em $guest_file" >&2
        exit 1
    fi
}

check_hash "$fixture/build/classes.dex" "$guest/m03-probe.dex"
check_hash "$fixture/public.libraries.txt" "$guest/art-root/etc/public.libraries.txt"
adb shell "test ! -e '$guest/arm64/no-boot.art'"

dalvikvm=/apex/com.android.art/bin/dalvikvm64
for variant in $selected; do
    expected_status=0
    guest_arg=
    case "$variant" in
        throw) guest_arg=throw; expected_status=1 ;;
    esac
    status=0
    adb shell "cd '$guest' && ANDROID_ROOT='$guest/art-root' timeout -k 2 30 strace -f -i -yy -o '$guest/m03-art-$variant.trace' '$dalvikvm' -Xint -Xusejit:false -Xnoimage-dex2oat '-Ximage:$guest/no-boot.art' '-Xbootclasspath:$bootclasspath' -Xuse-stderr-logger -verbose:gc,image,heap -cp '$guest/m03-probe.dex' DexProbe $guest_arg" \
        > "$output/$variant.stdout" 2> "$output/$variant.stderr" || status=$?
    printf '%s\n' "$status" > "$output/$variant.status"
    adb pull "$guest/m03-art-$variant.trace" "$output/$variant.trace"
    test "$status" -eq "$expected_status"
    grep -Fq 'Using CollectorTypeCMC GC.' "$output/$variant.stderr"
    grep -Fq 'Attempting to fall back to imageless running.' "$output/$variant.stderr"
    case "$variant" in
        return)
            printf '%s\n' 'dex: 42' 'exception: NumberFormatException' | cmp - "$output/$variant.stdout"
            ;;
        throw)
            test ! -s "$output/$variant.stdout"
            grep -Fxq 'Exception in thread "main" java.lang.IllegalStateException: aether-dex-probe' "$output/$variant.stderr"
            ;;
    esac
    printf 'ART Android %s: saída verificada, status %s\n' "$variant" "$status"
done
