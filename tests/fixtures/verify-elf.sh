#!/bin/sh
# Confere uma biblioteca ELF contra os critérios de admissão do primeiro marco:
# ELF64 AArch64 ET_DYN, PT_LOAD de 16 KiB sem W+E, sem dependências, TLS,
# inicializadores, relocações nem syscalls, e exatamente os símbolos pedidos
# exportados.
# Uso: verify-elf.sh <biblioteca.so> <símbolo[,símbolo...]> [sha256 esperado]
# Com ELF_RELOCATIONS=relative, exige relocações e aceita só
# R_AARCH64_RELATIVE (AET-007).
set -eu

[ $# -ge 2 ] || { echo "uso: $0 <biblioteca.so> <símbolo[,símbolo...]> [sha256]" >&2; exit 2; }
lib=$1
symbols=$(echo "$2" | tr ',' ' ')
expected_sha256=${3:-}
PAGE=16384

. "$(cd "$(dirname "$0")" && pwd)/ndk.sh"

failures=0
check() { # check <descrição> <comando...>
    desc=$1; shift
    if "$@" >/dev/null 2>&1; then echo "ok    $desc"; else echo "FALHA $desc"; failures=$((failures + 1)); fi
}
absent() { ! grep -Eq "$1" "$2"; }

tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
"$ndk_bin/llvm-readelf" -h "$lib" > "$tmp/h"
"$ndk_bin/llvm-readelf" -l -W "$lib" > "$tmp/l"
"$ndk_bin/llvm-readelf" -d "$lib" > "$tmp/d"
"$ndk_bin/llvm-readelf" -r "$lib" > "$tmp/r"
"$ndk_bin/llvm-readelf" --dyn-syms -W "$lib" > "$tmp/s"
"$ndk_bin/llvm-objdump" -d "$lib" > "$tmp/dis"

check "ELF64"                       grep -Eq 'Class: +ELF64' "$tmp/h"
check "AArch64"                     grep -Eq 'Machine: +AArch64' "$tmp/h"
check "ET_DYN"                      grep -Eq 'Type: +DYN' "$tmp/h"

# PT_LOAD: alinhamento >= 16 KiB, offset congruente a vaddr, nenhum W+E.
awk -v page=$PAGE '
    function hex(s,   i, c, v) {
        v = 0; s = tolower(s); sub(/^0x/, "", s)
        for (i = 1; i <= length(s); i++) v = v * 16 + index("0123456789abcdef", substr(s, i, 1)) - 1
        return v
    }
    $1 == "LOAD" {
        n++
        off = hex($2); va = hex($3); align = hex($NF)
        flags = ""; for (i = 7; i < NF; i++) flags = flags $i
        if (align < page) bad = bad " align(" $NF ")"
        if (off % page != va % page) bad = bad " congruencia(" $2 "," $3 ")"
        if (flags ~ /W/ && flags ~ /E/) bad = bad " W+E"
    }
    END { if (n == 0 || bad != "") { print bad; exit 1 } }
' "$tmp/l" > "$tmp/load" 2>&1 && load_ok=1 || load_ok=0
check "PT_LOAD presente, alinhado e congruente a 16 KiB, sem W+E" test "$load_ok" -eq 1

check "sem DT_NEEDED"               absent '\(NEEDED\)' "$tmp/d"
check "sem PT_TLS"                  absent ' TLS ' "$tmp/l"
check "sem inicializadores/finalizadores" absent '\((INIT|FINI|INIT_ARRAY|FINI_ARRAY|PREINIT_ARRAY)(SZ)?\)' "$tmp/d"
check "sem PT_INTERP"               absent 'INTERP' "$tmp/l"
if [ "${ELF_RELOCATIONS:-}" = relative ]; then
    grep -v R_AARCH64_RELATIVE "$tmp/r" > "$tmp/other" || true
    check "relocações presentes"        grep -q 'R_AARCH64_RELATIVE' "$tmp/r"
    check "só R_AARCH64_RELATIVE"       absent ' R_AARCH64_' "$tmp/other"
else
    check "sem relocações"              absent 'Relocation section' "$tmp/r"
fi
check "sem svc/hvc/smc"             absent '[[:space:]](svc|hvc|smc)[[:space:]]' "$tmp/dis"
check "sem símbolos indefinidos"    absent '[0-9]+: [0-9a-f]+ +[0-9]+ +[A-Z]+ +(GLOBAL|WEAK) +[A-Z]+ +UND ' "$tmp/s"
count=0
for symbol in $symbols; do
    count=$((count + 1))
    check "$symbol exportado como FUNC GLOBAL DEFAULT" \
        grep -Eq "FUNC +GLOBAL +DEFAULT +[0-9]+ $symbol\$" "$tmp/s"
done
if [ "$count" -eq 1 ]; then
    check "um único símbolo exportado" test "$(grep -Ec ' (GLOBAL|WEAK) ' "$tmp/s")" -eq 1
else
    check "exatamente $count símbolos exportados" test "$(grep -Ec ' (GLOBAL|WEAK) ' "$tmp/s")" -eq "$count"
fi

actual=$(shasum -a 256 "$lib" | cut -d' ' -f1)
if [ -n "$expected_sha256" ]; then
    check "SHA-256 igual ao registrado" test "$actual" = "$expected_sha256"
fi

echo "sha256 $actual  $(basename "$lib")"
[ "$failures" -eq 0 ] || { echo "$failures verificação(ões) falharam" >&2; exit 1; }
