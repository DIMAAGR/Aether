#!/bin/sh
set -eu
cd "$(dirname "$0")/../../.."
. tests/fixtures/ndk.sh
output=target/differential/aet-030/scheduler-probe
mkdir -p "$(dirname "$output")"
"$ndk_bin/clang" --target=aarch64-linux-android35 -O2 -fPIE -pie -Wall -Wextra -Werror \
    -Wl,-z,now,-z,max-page-size=16384,--build-id=sha1 \
    tests/fixtures/system-server/scheduler_probe.c -o "$output"
shasum -a 256 "$output"
