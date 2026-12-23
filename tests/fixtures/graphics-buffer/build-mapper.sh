#!/bin/sh
set -eu
cd "$(dirname "$0")/../../.."
. tests/fixtures/ndk.sh
out=target/m05-mapper
graphics=essentials/graphics
mkdir -p "$out/cutils" "$graphics"
header() {
    from=target/m05-audio/"${1##*/}"
    if ! test -s "$from"; then
        mkdir -p target/m05-audio
        curl -fsSL "https://android.googlesource.com/platform/${1%%:*}/+/refs/tags/android-15.0.0_r1/${1#*:}?format=TEXT" -o "$out/header.b64"
        base64 -D < "$out/header.b64" > "$out/header"
        test "$(shasum -a 256 "$out/header" | cut -d' ' -f1)" = "$2"
        mv "$out/header" "$from"
    fi
    test "$(shasum -a 256 "$from" | cut -d' ' -f1)" = "$2"
    ln -sf "$PWD/$from" "$out/$3"
}
header system/core:libcutils/include/cutils/native_handle.h af0277ffd3756c4c1047071742c362ef1b3f036552eefad98980266fc4660e9c cutils/native_handle.h
header hardware/interfaces:graphics/mapper/stable-c/include/android/hardware/graphics/mapper/IMapper.h 6ceeb9954652cc7fd3988a1e0ecb474f9be75fb59699a12e5c5b839cdf210442 IMapper.h
set -- "$ndk_bin/clang++" --target=aarch64-linux-android35 -std=c++20 -O2 -Wall -Wextra -Werror \
    -fno-exceptions -fno-rtti -nostdlib++ -isystem "$out" -Wl,-z,now,-z,max-page-size=16384,--build-id=sha1
"$@" -fPIC -shared -Wl,-soname,mapper.aether.so,-z,defs tests/fixtures/graphics-buffer/mapper.cpp \
    -o "$graphics/mapper.aether.so"
shasum -a 256 "$graphics/mapper.aether.so"
"$@" -fPIE -pie tests/fixtures/graphics-buffer/mapper_probe.cpp -ldl -o "$graphics/mapper-probe"
shasum -a 256 "$graphics/mapper-probe"
