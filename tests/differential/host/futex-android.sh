#!/bin/sh
# Repeats the existing AET-016 lifecycle oracle on an explicitly selected Android.
set -eu
cd "$(dirname "$0")/../../.."
if [ "$#" -ne 2 ] || [ "$1" != --serial ] || [ -z "$2" ]; then
    echo "uso: $0 --serial SERIAL" >&2
    exit 2
fi
serial=$2
. tests/fixtures/ndk.sh
adb="$sdk_root/platform-tools/adb"
tests/differential/runner/build.sh
runner=tests/differential/runner/build/aether-ref
fixture=tests/fixtures/linux-memory/futex.txt
out=target/differential/futex-android
mkdir -p "$out"
remote=$("$adb" -s "$serial" shell mktemp -d /data/local/tmp/aether-futex.XXXXXXXX)
case "$remote" in /data/local/tmp/aether-futex.*) ;; *) exit 1 ;; esac
trap '"$adb" -s "$serial" shell rm -rf -- "$remote"' EXIT
for path in "$runner" "$fixture"; do
    name=${path##*/}
    "$adb" -s "$serial" push "$path" "$remote/$name"
    expected=$(shasum -a 256 "$path")
    observed=$("$adb" -s "$serial" shell "sha256sum '$remote/$name'")
    test "${expected%% *}" = "${observed%% *}"
done
"$adb" -s "$serial" shell "chmod 700 '$remote/aether-ref'"
for round in 1 2 3 4 5 6 7 8 9 10; do
    "$adb" -s "$serial" shell "/system/bin/time -v timeout -k 2 15 '$remote/aether-ref' linux-memory '$remote/futex.txt'" \
        > "$out/$round.stdout" 2> "$out/$round.stderr"
    grep -Fxq 'memoria: futex_erros EAGAIN EINVAL EFAULT ETIMEDOUT' "$out/$round.stdout"
    grep -Eq '^filho [0-9]+: saída 0$' "$out/$round.stdout"
    sed -E 's/^filho [0-9]+: saída 0$/filho: saída 0/' "$out/$round.stdout" > "$out/$round.oracle"
    if [ "$round" != 1 ]; then cmp "$out/1.oracle" "$out/$round.oracle"; fi
    awk -v n="$round" '/^Real time \(s\): / {print n "\t" $4}' "$out/$round.stderr"
done
