#!/bin/sh
# Compila o runner de referência da suíte diferencial com o Android NDK r28c.
# Uso: ANDROID_NDK_HOME=/caminho/do/ndk ./build.sh
set -eu

here=$(cd "$(dirname "$0")" && pwd)
. "$here/../../fixtures/ndk.sh"

mkdir -p "$here/build"
cd "$here"
"$ndk_bin/clang" \
    --target=aarch64-linux-android$API_LEVEL \
    -O2 -fPIE -pie -Wall -Wextra -Werror \
    -ffile-prefix-map="$here"=. \
    -Wl,-z,max-page-size=16384 \
    -Wl,--build-id=sha1 \
    -o build/aether-ref \
    aether_ref.c -ldl
shasum -a 256 build/aether-ref
