#!/bin/sh
# Confere as fixtures da AET-001 e da AET-003 e a rejeição do build de 4 KiB.
# Uso: ANDROID_NDK_HOME=/caminho/do/ndk ./verify.sh
set -eu

here=$(cd "$(dirname "$0")" && pwd)
verify="$here/../verify-elf.sh"
build="$here/build"

echo "== libaether_fixture.so"
"$verify" "$build/libaether_fixture.so" aether_fixture_combine \
    cc9e37d908297713649098d02bd8c30c5f7086dcc3e709a56f3bb0a3ab235517
echo "== libaether_fault.so"
"$verify" "$build/libaether_fault.so" aether_fixture_trap \
    72c7dca9193a5d6b8510e9b198f7582941a17ad4a5249aa505ea863e22aef149

echo "== libaether_fixture_4k.so (precisa falhar no alinhamento)"
if out=$("$verify" "$build/libaether_fixture_4k.so" aether_fixture_combine \
    6ff50dd400135a979f1b43f7c17279bfab2d28c52a2f100cc84a570b126b93ba 2>&1); then
    echo "$out"
    echo "erro: o build de 4 KiB passou na verificação" >&2
    exit 1
fi
[ "$(echo "$out" | grep -c '^FALHA')" = 1 ] || { echo "$out" >&2; exit 1; }
echo "$out" | grep -q '^FALHA PT_LOAD' || { echo "erro: falha esperada em PT_LOAD" >&2; exit 1; }
echo "ok    build de 4 KiB rejeitado"

"$verify" "$build/libaether_stack_nx.so" aether_stack_nx \
    e9e7b38b00969bc24ce106e7e2a337f2316da1b98e962d3e43e49d4a5db581e2
