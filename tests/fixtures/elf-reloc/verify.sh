#!/bin/sh
# Confere as fixtures da AET-007: relocações relativas, RELRO e o caso fora
# do recorte com relocação simbólica.
# Uso: ANDROID_NDK_HOME=/caminho/do/ndk ./verify.sh
set -eu

here=$(cd "$(dirname "$0")" && pwd)
lib="$here/build/libaether_reloc.so"
abs="$here/build/libaether_reloc_abs.so"
. "$here/../ndk.sh"

echo "== libaether_reloc.so"
ELF_RELOCATIONS=relative "$here/../verify-elf.sh" "$lib" \
    aether_reloc_apply,aether_reloc_offset,aether_reloc_string,aether_reloc_data,aether_reloc_data_write,aether_relro_write \
    145ef35aadd4937b3013b68b05c58e706275e58f091b08d8b89bbb571175e07f

# PT_GNU_RELRO dentro de um PT_LOAD RW próprio, e .data num PT_LOAD RW
# seguinte, em outra página de 16 KiB.
"$ndk_bin/llvm-readelf" -l -W "$lib" | awk '
    function hex(s,   i, v) {
        v = 0; s = tolower(s); sub(/^0x/, "", s)
        for (i = 1; i <= length(s); i++) v = v * 16 + index("0123456789abcdef", substr(s, i, 1)) - 1
        return v
    }
    $1 == "LOAD" {
        flags = ""; for (i = 7; i < NF; i++) flags = flags $i
        layout = layout " " flags
        if (flags == "RW") { n_rw++; va[n_rw] = hex($3); end[n_rw] = hex($3) + hex($6) }
    }
    $1 == "GNU_RELRO" { r_start = hex($3); r_end = hex($3) + hex($6); relro++ }
    END {
        page = 16384
        ok = layout == " R RE RW RW" && relro == 1 && r_start == va[1] && r_end == end[1] \
            && int((r_end + page - 1) / page) * page <= int(va[2] / page) * page
        if (!ok) { print "FALHA layout:" layout; exit 1 }
        print "ok    PT_GNU_RELRO cobre o primeiro PT_LOAD RW; .data em página própria"
    }'

# A falta de `aether_relro_write` vem de um `str` explícito no início de
# PT_GNU_RELRO, onde fica `operations[0]`.
relro=$("$ndk_bin/llvm-readelf" -l -W "$lib" | awk '$1 == "GNU_RELRO" { sub(/^0x0*/, "0x", $3); print $3 }')
target=$(ndk_bin=$ndk_bin "$here/../access-target.sh" "$lib" aether_relro_write) \
    || { echo "FALHA aether_relro_write sem str"; exit 1; }
[ "$target" = "str $relro" ] \
    && echo "ok    aether_relro_write: $target, início de PT_GNU_RELRO" \
    || { echo "FALHA aether_relro_write: $target, RELRO em $relro"; exit 1; }

echo "== libaether_reloc_abs.so"
"$ndk_bin/llvm-readelf" -r -W "$abs" | grep -q 'R_AARCH64_ABS64 .* aether_abs_target' \
    && echo "ok    relocação simbólica R_AARCH64_ABS64 para aether_abs_target" \
    || { echo "FALHA relocação simbólica ausente"; exit 1; }
actual=$(shasum -a 256 "$abs" | cut -d' ' -f1)
[ "$actual" = a1c815ca0813fb84ed733a30487f31ae8f3bbb4bad1746426cf85daa2ba0b2d1 ] \
    && echo "ok    SHA-256 igual ao registrado" \
    || { echo "FALHA SHA-256 $actual"; exit 1; }
