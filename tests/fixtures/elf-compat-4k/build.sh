#!/bin/sh
# Compila as fixtures da AET-061 (ELF 4 KiB compatível com RELRO e controle
# negativo com conflito W^X) com o Android NDK r28c.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
. "$here/../ndk.sh"

# Layout compatível W^X: p_align=4096 com PT_GNU_RELRO separando R-X de .data mutável.
build_elf "$here" 4096 compat_4k.c libaether_compat_4k_relro.so -Wl,-z,relro -Wl,-z,now
# Controle negativo: sem PT_GNU_RELRO, R-X e RW mutável dividem a mesma página de 16 KiB.
build_elf "$here" 4096 compat_4k.c libaether_compat_4k_conflict.so

cd "$here/build"
shasum -a 256 libaether_compat_4k_relro.so libaether_compat_4k_conflict.so
