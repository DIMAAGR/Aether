#!/bin/sh
# Collect the Android side before comparing a hosted implementation.
set -eu
cd "$(dirname "$0")/../.."
. tests/fixtures/ndk.sh
out=target/differential/graphics-buffer
"$ndk_bin/clang" --target=aarch64-linux-android35 -Wall -Wextra -Werror -O2 \
    -Wl,-z,now,-z,max-page-size=16384,--build-id=sha1 \
    tests/fixtures/graphics-buffer/probe.c -landroid -o "$out"
tests/differential/reference.sh check
serial=$(tests/differential/reference.sh serial)
device() { "$sdk_root/platform-tools/adb" -s "$serial" "$@"; }
guest=/data/local/tmp/aether-graphics-buffer
device push "$out" "$guest"
digest=$(shasum -a 256 "$out" | cut -d' ' -f1)
test "$(device shell sha256sum "$guest")" = "$digest  $guest"
echo "$digest"
device shell "$guest"
