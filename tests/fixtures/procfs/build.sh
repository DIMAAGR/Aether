#!/bin/sh
set -eu
here=$(cd "$(dirname "$0")" && pwd)
. "$here/../ndk.sh"
cd "$here"
mkdir -p build
"$ndk_bin/clang" --target=aarch64-linux-android35 -O2 -fPIE -pie -Wall -Wextra -Werror \
    -Wl,-z,now,-z,max-page-size=16384,--build-id=sha1 probe.c -o build/procfs-probe
if [ "${1:-}" = memory ]; then
    "$ndk_bin/clang" --target=aarch64-linux-android35 -O2 -fPIE -pie -Wall -Wextra -Werror \
        -DAETHER_PROCFS_MEMORY_PROBE -Wl,-z,now,-z,max-page-size=16384,--build-id=sha1 \
        probe.c -o build/procfs-memory-probe
    shasum -a 256 build/procfs-memory-probe
else
    shasum -a 256 build/procfs-probe
fi
