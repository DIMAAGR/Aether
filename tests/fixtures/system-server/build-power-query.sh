#!/bin/sh
set -eu
cd "$(dirname "$0")/../../.."
. tests/fixtures/ndk.sh
out=target/differential/aet-030/power-query
mkdir -p "$(dirname "$out")"
"$ndk_bin/clang" --target=aarch64-linux-android35 -O2 -ffixed-x18 -fPIE -pie \
    -Wall -Wextra -Werror -Wl,-z,now,-z,max-page-size=16384,--build-id=sha1 \
    tests/fixtures/system-server/power_query.c -lbinder_ndk -o "$out"
shasum -a 256 "$out"
