#!/bin/sh
# Compila as fixtures da AET-007 com o Android NDK r28c.
# Uso: ANDROID_NDK_HOME=/caminho/do/ndk ./build.sh
set -eu

here=$(cd "$(dirname "$0")" && pwd)
. "$here/../ndk.sh"

# Relocações relativas e RELRO, no padrão do NDK (DT_RELA, BIND_NOW).
build_elf "$here" 16384 reloc.c libaether_reloc.so -Wl,--version-script=exports.map -Wl,-z,relro
# Relocação simbólica: fora do recorte da AET-007.
build_elf "$here" 16384 abs.c libaether_reloc_abs.so -Wl,--version-script=exports-abs.map -Wl,-z,relro

rm -f "$here/build/probe-default.so"
cd "$here/build"
shasum -a 256 libaether_reloc.so libaether_reloc_abs.so
