#!/bin/sh
# Compila a fixture da AET-006 com o Android NDK r28c.
# Uso: ANDROID_NDK_HOME=/caminho/do/ndk ./build.sh
set -eu

here=$(cd "$(dirname "$0")" && pwd)
. "$here/../ndk.sh"

build_elf "$here" 16384 data.c libaether_data.so -Wl,--version-script=exports.map

cd "$here/build"
shasum -a 256 libaether_data.so
