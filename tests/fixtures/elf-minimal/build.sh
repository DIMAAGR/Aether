#!/bin/sh
# Compila as fixtures da AET-001 e da AET-003 com o Android NDK r28c.
# Uso: ANDROID_NDK_HOME=/caminho/do/ndk ./build.sh
set -eu

here=$(cd "$(dirname "$0")" && pwd)
. "$here/../ndk.sh"

build_elf "$here" 16384 fixture.c libaether_fixture.so -Wl,--version-script=exports.map
build_elf "$here" 16384 fault.c libaether_fault.so
# Mesma fonte linkada para páginas de 4 KiB: precisa ser rejeitada.
build_elf "$here" 4096 fixture.c libaether_fixture_4k.so -Wl,--version-script=exports.map

cd "$here/build"
shasum -a 256 libaether_fixture.so libaether_fault.so libaether_fixture_4k.so
