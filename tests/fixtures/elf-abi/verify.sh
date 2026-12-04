#!/bin/sh
set -eu
here=$(cd "$(dirname "$0")" && pwd)
. "$here/../ndk.sh"
lib="$here/build/libaether_abi.so"
"$here/../verify-elf.sh" "$lib" aether_abi_mix,aether_abi_low16 \
    759c02a3190cb6129a56f9108f941e7ee75fdb7602234df4dc73cf782668514b

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
"$ndk_bin/llvm-objdump" -d "$lib" > "$tmp/elf"
if grep -Eq '(^|[^[:alnum:]_])[wx]18([^[:alnum:]_]|$)' "$tmp/elf"; then
    echo "uso do registrador reservado x18 na fixture" >&2
    exit 1
fi
# Mesmo compilador e mesmo C. Com este prólogo, x29 = SP de entrada - 16.
for target in arm64-apple-macos11 aarch64-linux-android35; do
    output="$tmp/$target.s"
    "$ndk_bin/clang" --target="$target" -ffreestanding -O2 -S "$here/abi.c" -o "$output"
    grep -Eq 'stp[[:space:]]+x29, x30, \[sp, #-16\]!' "$output"
    grep -Eq 'mov[[:space:]]+x29, sp' "$output"
    grep -Eq 'ldrsb[[:space:]]+[wx][0-9]+, \[x29, #16\]' "$output"
    case "$target" in arm64-apple-*) offset=18 ;; *) offset=24 ;; esac
    grep -Eq "ldrh[[:space:]]+w[0-9]+, \[x29, #$offset\]" "$output"
done
echo "uint16_t na pilha: SP de entrada +2 em Darwin, +8 em Android"
