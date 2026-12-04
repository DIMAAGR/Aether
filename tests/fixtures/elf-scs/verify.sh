#!/bin/sh
set -eu
here=$(cd "$(dirname "$0")" && pwd)
. "$here/../ndk.sh"

scs="$here/build/libaether_scs.so"
normal="$here/build/libaether_scs_control.so"
"$here/../verify-elf.sh" "$scs" aether_scs_chain dd766c23288824fd15e19eda4029990cd2340ba0659a6a3d2f56d0d5b7e60104
"$here/../verify-elf.sh" "$normal" aether_scs_chain da26f9e1cc892c8008be1c60e354bffeb034a186d56f3a6ef5c8ef622d11e8af
code=$("$ndk_bin/llvm-objdump" -d "$scs")
test "$(printf '%s\n' "$code" | grep -Ec 'f800865e[[:space:]]+str')" = 2
test "$(printf '%s\n' "$code" | grep -Ec 'f85f8e5e[[:space:]]+ldr')" = 2
if "$ndk_bin/llvm-objdump" -d "$normal" | grep -Eq 'f800865e|f85f8e5e'; then
    echo "ShadowCallStack encontrado no controle" >&2
    exit 1
fi
