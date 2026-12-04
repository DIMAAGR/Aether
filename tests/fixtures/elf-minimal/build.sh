#!/bin/sh
# Compila a fixture AET-001 com o Android NDK r28c para arm64-v8a.
# Uso: ANDROID_NDK_HOME=/caminho/do/ndk ./build.sh
set -eu

EXPECTED_NDK="28.2.13676358"
API_LEVEL=35

here=$(cd "$(dirname "$0")" && pwd)
ndk=${ANDROID_NDK_HOME:-"$HOME/Library/Android/sdk/ndk/$EXPECTED_NDK"}

revision=$(sed -n 's/^Pkg.Revision = //p' "$ndk/source.properties")
if [ "$revision" != "$EXPECTED_NDK" ]; then
    echo "erro: NDK $EXPECTED_NDK esperado, encontrado '$revision' em $ndk" >&2
    exit 1
fi

clang="$ndk/toolchains/llvm/prebuilt/darwin-x86_64/bin/clang"
out="$here/build"
mkdir -p "$out"

cd "$here"
build() {
    source=$1
    library=$2
    shift 2
    "$clang" \
        --target=aarch64-linux-android$API_LEVEL \
        -O2 -fPIC -ffreestanding \
        -fvisibility=hidden \
        -fno-stack-protector \
        -fno-asynchronous-unwind-tables -fno-unwind-tables \
        -ffile-prefix-map="$here"=. \
        -nostdlib -shared \
        "-Wl,-soname,$library" \
        "$@" \
        -Wl,-z,max-page-size=16384 \
        -Wl,-z,defs \
        -Wl,-z,norelro \
        -Wl,--build-id=sha1 \
        -Wl,--hash-style=gnu \
        -o "$out/$library" \
        "$source"
}

build fixture.c libaether_fixture.so -Wl,--version-script=exports.map
build fault.c libaether_fault.so
shasum -a 256 "$out/libaether_fixture.so" "$out/libaether_fault.so"
