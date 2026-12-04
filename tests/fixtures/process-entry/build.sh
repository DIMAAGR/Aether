#!/bin/sh
set -eu
here=$(cd "$(dirname "$0")" && pwd)
. "$here/../ndk.sh"
cd "$here"
mkdir -p build
pie() {
    "$ndk_bin/clang" --target=aarch64-linux-android35 -O2 -fPIE -pie -ffreestanding \
        -fvisibility=hidden -fno-stack-protector -nostdlib -Wl,-e,_start,-z,now,-z,max-page-size=16384,--build-id=sha1 \
        "$@"
}
pie interp.S -Wl,--no-dynamic-linker -o build/aether-interp
pie start.S entry.c -Wl,--dynamic-linker,/data/local/tmp/aether-diff/aether-interp -o build/entry
pie start.S entry.c -Wl,--dynamic-linker,/data/local/tmp/aether-diff/absent-interp -o build/missing
pie start.S entry.c -DWITH_BIONIC -Wl,--dynamic-linker,/system/bin/linker64 -lc -o build/bionic-entry
