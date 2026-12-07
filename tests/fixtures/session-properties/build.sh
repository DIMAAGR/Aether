#!/bin/sh
set -eu
cd "$(dirname "$0")/../../.."
. tests/fixtures/ndk.sh
out=target/differential/aet-030/session-properties-probe
mkdir -p "$(dirname "$out")"
"$ndk_bin/clang" --target=aarch64-linux-android35 -O2 -fPIE -pie -Wall -Wextra -Werror \
    -Wl,-z,now,-z,max-page-size=16384,--build-id=sha1 \
    tests/fixtures/session-properties/probe.c -o "$out"
shasum -a 256 "$out"
