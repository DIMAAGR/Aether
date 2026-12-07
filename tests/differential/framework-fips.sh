#!/bin/sh
# Test the original and hosted FIPS modules on the locked Android reference.
set -eu
cd "$(dirname "$0")/../.."
. tests/fixtures/ndk.sh
[ "$#" -eq 2 ] || { echo "usage: $0 WORK_DIRECTORY NEW_LOG_DIRECTORY" >&2; exit 2; }
work=$(cd "$1" && pwd)
mkdir "$2"
logs=$(cd "$2" && pwd)
library="$work/hosted-libcrypto.so"
broken="$logs/libcrypto-broken.so"
probe="$logs/inspect-fips"

"$ndk_bin/clang" --target=aarch64-linux-android35 -O2 -ffixed-x18 -fPIE -pie \
    -Wall -Wextra -Werror -Wl,-z,now,-z,max-page-size=16384 \
    tests/fixtures/framework-probe/inspect_fips.c -ldl -o "$probe"
(
    cd "$work/boringssl-upstream"
    GOTOOLCHAIN=local GOCACHE="$work/go-cache" "$work/go/bin/go" run \
        util/fipstools/break-hash.go "$library" "$broken"
) > "$logs/break-hash.log"

tests/differential/reference.sh check
serial=$(tests/differential/reference.sh serial)
sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}
adb="$sdk/platform-tools/adb"
remote=$("$adb" -s "$serial" shell mktemp -d /data/local/tmp/aether-crypto.XXXXXXXX)
trap '"$adb" -s "$serial" shell rm -rf -- "$remote"' EXIT
for artifact in "$probe" "$library" "$broken"; do
    name=${artifact##*/}
    hash=$(shasum -a 256 "$artifact" | cut -d' ' -f1)
    printf '%s  %s\n' "$hash" "$name" >> "$logs/input.sha256"
    "$adb" -s "$serial" push "$artifact" "$remote/$name"
    test "$("$adb" -s "$serial" shell sha256sum "$remote/$name" | cut -d' ' -f1)" = "$hash"
done
"$adb" -s "$serial" shell chmod 700 "$remote/inspect-fips"

run() {
    name=$1
    image=$2
    status=0
    "$adb" -s "$serial" shell "$remote/inspect-fips" "$image" \
        > "$logs/$name.stdout" 2> "$logs/$name.stderr" || status=$?
    printf '%s\n' "$status" > "$logs/$name.status"
    printf '%s status=%s\n' "$name" "$status"
}

run reference /apex/com.android.conscrypt/lib64/libcrypto.so
run hosted "$remote/hosted-libcrypto.so"
run broken "$remote/libcrypto-broken.so"
for mode in reference hosted; do
    test "$(cat "$logs/$mode.status")" -eq 0
    grep -Fx 'boringssl: integrity and SHA-256 vector passed' "$logs/$mode.stdout"
done
test "$(cat "$logs/broken.status")" -eq 134
grep -F 'FIPS integrity test failed' "$logs/broken.stderr"
