#!/bin/sh
# Gera e confere todas as fixtures ELF. Uso: ANDROID_NDK_HOME=... ./build-all.sh
set -eu

here=$(cd "$(dirname "$0")" && pwd)
for fixture in elf-minimal elf-data elf-reloc elf-import elf-lifecycle elf-abi elf-scs process-entry native-probe probe-apk; do
    echo "## $fixture"
    "$here/$fixture/build.sh"
    "$here/$fixture/verify.sh"
done
echo "fixtures geradas e verificadas"
