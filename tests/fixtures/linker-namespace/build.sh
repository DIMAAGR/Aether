#!/bin/sh
set -eu
here=$(cd "$(dirname "$0")" && pwd)
. "$here/../ndk.sh"
cd "$here"
mkdir -p build/left build/right

for side in left right; do
    value=7
    if [ "$side" = right ]; then value=35; fi
    "$ndk_bin/clang" --target=aarch64-linux-android35 -O2 -fPIC -shared -nostdlib \
        -fvisibility=hidden -fno-stack-protector -Wall -Wextra -Werror \
        -DNAMESPACE_VALUE="$value" -Wl,-soname,libcollision.so,-z,now,-z,max-page-size=16384,--build-id=sha1 \
        provider.c -o "build/$side/libcollision.so"
done

"$ndk_bin/clang" --target=aarch64-linux-android35 -O2 -fPIE -pie -ffreestanding \
    -fvisibility=hidden -fno-stack-protector -nostdlib -Wall -Wextra -Werror \
    -Wl,-e,_start,-z,now,-z,max-page-size=16384,--build-id=sha1,--dynamic-linker,/system/bin/linker64 \
    ../process-entry/start.S namespace.c -ldl -lc -o build/linker-namespace
