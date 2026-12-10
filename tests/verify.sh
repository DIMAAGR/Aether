#!/bin/sh
# Verificação headless das provas no macOS ARM64. --android inclui a referência.
set -eu
cd "$(dirname "$0")/.."
case "$#:${1:-}" in
    0:|1:--android) ;;
    *) echo "uso: tests/verify.sh [--android]" >&2; exit 2 ;;
esac

# A versão de certificação não altera o MSRV de Cargo.toml nem o rustup global.
rust_version=1.100.1
host=$(rustc -vV | sed -n 's/^host: //p')
if [ "$(uname -sm)" != "Darwin arm64" ] || [ "$host" != aarch64-apple-darwin ]; then
    echo "a prova requer macOS ARM64 e Rust aarch64-apple-darwin" >&2
    exit 1
fi
for tool in rustc cargo; do
    version=$("$tool" --version)
    case "$version" in
        "$tool $rust_version "*) echo "$version" ;;
        *) echo "esperado $tool $rust_version, encontrado $version" >&2; exit 1 ;;
    esac
done

sw_vers
xcrun clang --version
javac -version
python3 --version
cargo fmt --check
tests/fixtures/build-all.sh
cargo clippy --locked --all-targets -- -D warnings
python3 tests/differential/correctness.py
python3 tests/fixtures/dex-probe/art_high_heap/colab/test_recipe.py
python3 -I tests/support/check_artifacts.py

if [ "${1:-}" = --android ]; then
    tests/differential/run.sh --hashes
    python3 tests/differential/host/thread_pointer.py
    tests/differential/art-clock.sh
fi
