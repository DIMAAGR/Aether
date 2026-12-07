#!/bin/sh
set -eu
cd "$(dirname "$0")/../../.."
. tests/fixtures/ndk.sh
out=target/differential/aet-030/nanosleep-probe
mkdir -p "$(dirname "$out")"
"$ndk_bin/clang" --target=aarch64-linux-android35 -O2 -fPIE -pie -Wall -Wextra -Werror \
    -Wl,-z,now,-z,max-page-size=16384,--build-id=sha1 \
    tests/fixtures/system-server/nanosleep.c -o "$out"
shasum -a 256 "$out"
