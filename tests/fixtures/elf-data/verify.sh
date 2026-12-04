#!/bin/sh
# Confere a fixture da AET-006 e o layout de dados, BSS e proteções.
# Uso: ANDROID_NDK_HOME=/caminho/do/ndk ./verify.sh
set -eu

here=$(cd "$(dirname "$0")" && pwd)
lib="$here/build/libaether_data.so"
. "$here/../ndk.sh"

echo "== libaether_data.so"
"$here/../verify-elf.sh" "$lib" \
    aether_data_sum,aether_data_add,aether_bss_nonzero,aether_bss_fill,aether_rodata_read,aether_rodata_write,aether_text_write,aether_data_execute \
    9e03ad35208bd6f94e2fc2287794686d8051f9aa93a1cc712917f780fc1288e8

# Três PT_LOAD: R, R E e RW, com o BSS (memsz > filesz) só no RW e
# ocupando páginas de 16 KiB além do conteúdo do arquivo.
"$ndk_bin/llvm-readelf" -l -W "$lib" | awk '
    function hex(s,   i, v) {
        v = 0; s = tolower(s); sub(/^0x/, "", s)
        for (i = 1; i <= length(s); i++) v = v * 16 + index("0123456789abcdef", substr(s, i, 1)) - 1
        return v
    }
    $1 == "LOAD" {
        flags = ""; for (i = 7; i < NF; i++) flags = flags $i
        layout = layout " " flags
        va = hex($3); filesz = hex($5); memsz = hex($6)
        if (flags == "RW") { file_end = va + filesz; mem_end = va + memsz }
        else if (memsz != filesz) bad = 1
    }
    END {
        page = 16384
        file_page_end = int((file_end + page - 1) / page) * page
        if (layout != " R RE RW" || bad || mem_end <= file_page_end) {
            print "FALHA layout:" layout; exit 1
        }
        printf "ok    PT_LOAD R, R E e RW; BSS de %d bytes além da página do arquivo\n", mem_end - file_page_end
    }'

# As funções de falta acessam exatamente o objeto que dá nome a cada caso.
# Escrever num objeto `const` ou converter ponteiros entre código e dados é
# comportamento definido pela implementação ou indefinido em C, então o
# acesso é conferido no binário gerado.
address() {
    "$ndk_bin/llvm-nm" "$lib" | awk -v name="$1" '$3 == name { sub(/^0*/, "", $1); print "0x" $1 }'
}
for check in "aether_rodata_write str constant" "aether_text_write str code_target" \
    "aether_data_execute b table"; do
    set -- $check
    target=$(ndk_bin=$ndk_bin "$here/../access-target.sh" "$lib" "$1") \
        || { echo "FALHA $1 sem acesso reconhecido"; exit 1; }
    expected="$2 $(address "$3")"
    [ "$target" = "$expected" ] \
        && echo "ok    $1: $target ($3)" \
        || { echo "FALHA $1: $target, esperado $expected"; exit 1; }
done
