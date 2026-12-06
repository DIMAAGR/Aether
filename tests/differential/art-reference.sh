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
    1:return|1:throw|1:memory|1:references|1:barriers|1:clock) selected=$1 ;;
    *) echo "uso: $0 [return|throw|memory|references|barriers|clock]" >&2; exit 2 ;;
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
if [ "$selected" = memory ] || [ "$selected" = references ] || [ "$selected" = barriers ]; then
    case "$selected" in
        memory) class=ArtMemoryProbe; source="$fixture/$class.java" ;;
        references) class=HighHeapDexProbe; source="$fixture/art_high_heap/$class.java" ;;
        barriers) class=HighHeapBarrierProbe; source="$fixture/art_high_heap/$class.java" ;;
    esac
    work=$(mktemp -d "${TMPDIR:-/tmp}/aether-art-probe.XXXXXXXX")
    trap 'rm -rf "$work"' EXIT HUP INT TERM
    javac --release 11 -d "$work" "$source"
    "$sdk/build-tools/36.1.0/d8" --debug --min-api 35 --output "$work" "$work"/"$class"*.class
    dex="$guest/m03-$selected.dex"
    adb push "$work/classes.dex" "$dex"
    check_hash "$work/classes.dex" "$dex"
    cp "$work/classes.dex" "$output/$selected.dex"
    adb shell "sha256sum '$dalvikvm' /apex/com.android.art/lib64/libart.so '$dex'" \
        > "$output/$selected.sha256"
    head -2 "$output/$selected.sha256" | while read -r digest path; do
        grep -Fxq "$digest  $path" "$here/art.lock"
    done
    adb shell "cd '$guest' && ANDROID_ROOT='$guest/art-root' timeout -k 2 30 '$dalvikvm' -Xint -Xusejit:false -Xnoimage-dex2oat '-Ximage:$guest/no-boot.art' '-Xbootclasspath:$bootclasspath' -Xms16m -Xmx256m -Xuse-stderr-logger -verbose:gc -cp '$dex' '$class'" \
        > "$output/$selected.stdout" 2> "$output/$selected.stderr"
    grep -Fq 'Using CollectorTypeCMC GC.' "$output/$selected.stderr"
    grep -Fq 'Explicit concurrent mark compact GC freed' "$output/$selected.stderr"
    if [ "$selected" = references ]; then
        printf '%s\n' 'heap dex: null, fields, arrays, primitives, CAS, roots = 42' |
            cmp - "$output/references.stdout"
        cat "$output/references.stdout"
        exit 0
    fi
    if [ "$selected" = barriers ]; then
        test "$(grep -c 'Explicit concurrent mark compact GC freed' "$output/barriers.stderr")" -eq 5
        printf '%s\n' 'heap barriers: statics, fields, arrays, arraycopy, CAS, weak, 5 GCs = 883942959064647' |
            cmp - "$output/barriers.stdout"
        cat "$output/barriers.stdout"
        exit 0
    fi
    python3 - "$output/memory.stdout" <<'PY'
from pathlib import Path
import sys

observed = {}
for line in Path(sys.argv[1]).read_text().splitlines():
    phase, value = line.split("\t", 1)
    key, amount = value.split(":", 1)
    observed.setdefault(phase, {})[key] = int(amount.split()[0])
required = {"VmSize", "VmHWM", "VmRSS", "RssAnon", "Threads", "Pss", "Private_Dirty", "JavaUsedBytes"}
assert observed.keys() == {"before", "live", "after-gc"}
assert all(row.keys() == required for row in observed.values())
used = {phase: row["JavaUsedBytes"] for phase, row in observed.items()}
assert used["live"] - used["before"] >= 63 << 20
assert used["live"] - used["after-gc"] >= 63 << 20
PY
    cat "$output/memory.stdout"
    exit 0
fi
for variant in $selected; do
    trace_args=
    if [ "$variant" = clock ]; then
        trace_args='-s 1024 -e trace=clock_gettime,openat,read,close,write,exit_group'
        adb shell "sha256sum '$dalvikvm' /apex/com.android.art/lib64/libart.so" \
            > "$output/clock.sha256"
        while read -r digest path; do
            grep -Fxq "$digest  $path" "$here/art.lock"
        done < "$output/clock.sha256"
    fi
    expected_status=0
    guest_arg=
    case "$variant" in
        throw) guest_arg=throw; expected_status=1 ;;
    esac
    status=0
    adb shell "cd '$guest' && ANDROID_ROOT='$guest/art-root' timeout -k 2 30 strace -f -i -yy $trace_args -o '$guest/m03-art-$variant.trace' '$dalvikvm' -Xint -Xusejit:false -Xnoimage-dex2oat '-Ximage:$guest/no-boot.art' '-Xbootclasspath:$bootclasspath' -Xuse-stderr-logger -verbose:gc,image,heap -cp '$guest/m03-probe.dex' DexProbe $guest_arg" \
        > "$output/$variant.stdout" 2> "$output/$variant.stderr" || status=$?
    printf '%s\n' "$status" > "$output/$variant.status"
    adb pull "$guest/m03-art-$variant.trace" "$output/$variant.trace"
    test "$status" -eq "$expected_status"
    grep -Fq 'Using CollectorTypeCMC GC.' "$output/$variant.stderr"
    grep -Fq 'Attempting to fall back to imageless running.' "$output/$variant.stderr"
    case "$variant" in
        return|clock)
            printf '%s\n' 'dex: 42' 'exception: NumberFormatException' | cmp - "$output/$variant.stdout"
            ;;
        throw)
            test ! -s "$output/$variant.stdout"
            grep -Fxq 'Exception in thread "main" java.lang.IllegalStateException: aether-dex-probe' "$output/$variant.stderr"
            ;;
    esac
    printf 'ART Android %s: saída verificada, status %s\n' "$variant" "$status"
done
