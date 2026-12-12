#!/bin/sh
# Requires the reference AVD running. Keep the device probe outside /data/system.
set -eu
cd "$(dirname "$0")/../.."
. tests/fixtures/ndk.sh
tests/differential/reference.sh check
serial=$(tests/differential/reference.sh serial)
adb="$sdk_root/platform-tools/adb"
out=target/differential/aet-030/utimensat
mkdir -p "$(dirname "$out")"
"$ndk_bin/clang" --target=aarch64-linux-android35 -O2 -fPIE -pie -Wall -Wextra -Werror \
    -Wl,-z,now,-z,max-page-size=16384,--build-id=sha1 \
    tests/fixtures/system-server/utimensat.c -o "$out"
shasum -a 256 "$out"
dir=$("$adb" -s "$serial" shell mktemp -d /data/local/tmp/aether-times.XXXXXXXX)
case "$dir" in /data/local/tmp/aether-times.????????) ;; *) exit 1 ;; esac
trap '"$adb" -s "$serial" shell "rm -f $dir/record $dir/probe && rmdir $dir"' EXIT
"$adb" -s "$serial" push "$out" "$dir/probe"
"$adb" -s "$serial" shell "cd $dir && chmod 700 probe && ./probe"
cargo test --locked --lib utimensat
