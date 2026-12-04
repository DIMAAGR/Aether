#!/bin/sh
# Executa a suíte diferencial contra o Android de referência (AET-005).
#
# Uso: tests/differential/run.sh [--no-start] [--hashes] [--save <arquivo>] [filtro...]
#   --no-start   não inicia o emulador; usa o do AVD de referência se ele já
#                estiver no ar e, sem ele, registra os casos como não executados
#   --hashes     verifica também os hashes locais da imagem fixada
#   --save       copia o resultado estruturado para <arquivo>
#   filtro       executa apenas os casos cujo id contém o texto
#
# Prepara as fixtures e o runner Android, reaproveita ou inicia o emulador,
# confere o ambiente contra reference.lock e roda `cargo test --test
# differential`. A saída é 0 só quando todos os casos coincidem com a
# classificação esperada em cases.tsv.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
start=yes
check_hashes=
save=
while [ $# -gt 0 ]; do
    case "$1" in
        --no-start) start=no; shift ;;
        --hashes) check_hashes=--hashes; shift ;;
        --save) save=$2; shift 2 ;;
        *) break ;;
    esac
done

for artifact in elf-scs/build/libaether_scs.so elf-scs/build/libaether_scs_control.so process-entry/build/entry process-entry/build/aether-interp process-entry/build/missing process-entry/build/bionic-entry elf-abi/build/libaether_abi.so elf-import/build/libaether_import.so elf-import/build/libaether_provider.so elf-lifecycle/build/libaether_lifecycle.so elf-lifecycle/build/libaether_provider.so elf-minimal/build/libaether_stack_nx.so elf-reloc/build/libaether_reloc.so elf-reloc/build/libaether_reloc_abs.so elf-minimal/build/libaether_fixture.so elf-data/build/libaether_data.so \
    native-probe/build/libprobe.so probe-apk/build/probe.apk; do
    [ -f "$root/tests/fixtures/$artifact" ] || { "$root/tests/fixtures/build-all.sh"; break; }
done
"$here/runner/build.sh" > /dev/null

if [ "$start" = yes ]; then
    "$here/reference.sh" start
fi
serial=$("$here/reference.sh" serial)
if [ -n "$serial" ]; then
    "$here/reference.sh" check "$check_hashes"
else
    echo "emulador de referência indisponível: os casos serão registrados como não executados" >&2
fi

status=0
ANDROID_SERIAL=$serial cargo test --locked --manifest-path "$root/Cargo.toml" -q --test differential -- "$@" || status=$?
if [ -n "$save" ]; then
    mkdir -p "$(dirname "$save")"
    cp "$root/target/differential/resultado.json" "$save"
    echo "resultado copiado para $save"
fi
exit "$status"
