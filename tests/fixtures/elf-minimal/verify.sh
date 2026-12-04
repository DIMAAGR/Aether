#!/bin/sh
# Confere a fixture AET-001 contra os critérios de admissão do primeiro marco.
# Uso: ANDROID_NDK_HOME=/caminho/do/ndk ./verify.sh [caminho/da/lib.so]
set -eu

EXPECTED_NDK="28.2.13676358"
EXPECTED_SHA256="cc9e37d908297713649098d02bd8c30c5f7086dcc3e709a56f3bb0a3ab235517"
SYMBOL="aether_fixture_combine"
PAGE=16384

here=$(cd "$(dirname "$0")" && pwd)
ndk=${ANDROID_NDK_HOME:-"$HOME/Library/Android/sdk/ndk/$EXPECTED_NDK"}
bin="$ndk/toolchains/llvm/prebuilt/darwin-x86_64/bin"
lib=${1:-"$here/build/libaether_fixture.so"}

failures=0
check() { # check <descrição> <comando...>
    desc=$1; shift
    if "$@" >/dev/null 2>&1; then echo "ok    $desc"; else echo "FALHA $desc"; failures=$((failures + 1)); fi
}
absent() { ! grep -Eq "$1" "$2"; }

tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
"$bin/llvm-readelf" -h "$lib" > "$tmp/h"
"$bin/llvm-readelf" -l -W "$lib" > "$tmp/l"
"$bin/llvm-readelf" -d "$lib" > "$tmp/d"
"$bin/llvm-readelf" -r "$lib" > "$tmp/r"
"$bin/llvm-readelf" --dyn-syms -W "$lib" > "$tmp/s"
"$bin/llvm-objdump" -d "$lib" > "$tmp/dis"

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
check "sem relocações"              absent 'Relocation section' "$tmp/r"
check "sem svc/hvc/smc"             absent '[[:space:]](svc|hvc|smc)[[:space:]]' "$tmp/dis"
check "sem símbolos indefinidos"    absent '[0-9]+: [0-9a-f]+ +[0-9]+ +[A-Z]+ +(GLOBAL|WEAK) +[A-Z]+ +UND ' "$tmp/s"
check "$SYMBOL exportado como FUNC GLOBAL DEFAULT" \
    grep -Eq "FUNC +GLOBAL +DEFAULT +[0-9]+ $SYMBOL\$" "$tmp/s"
check "um único símbolo exportado"  test "$(grep -Ec ' (GLOBAL|WEAK) ' "$tmp/s")" -eq 1

actual=$(shasum -a 256 "$lib" | cut -d' ' -f1)
check "SHA-256 igual ao registrado" test "$actual" = "$EXPECTED_SHA256"

echo "sha256 $actual"
[ "$failures" -eq 0 ] || { echo "$failures verificação(ões) falharam" >&2; exit 1; }
