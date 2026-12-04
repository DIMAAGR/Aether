#!/bin/sh
# Confere o Native Probe (AET-065) e seu build de controle.
# Uso: ANDROID_NDK_HOME=/caminho/do/ndk ./verify.sh
set -eu

here=$(cd "$(dirname "$0")" && pwd)
verify="$here/../verify-elf.sh"

echo "== libprobe.so (retorno 42)"
"$verify" "$here/build/libprobe.so" aether_probe \
    b3e0f52e6e0280b689c4ce37b5dbe2afbbc3012306e943ccfe3e45e8e278df20
echo "== libprobe_control.so (retorno 7)"
"$verify" "$here/build/libprobe_control.so" aether_probe \
    bb125e4c6f0e96f5b44e538abce60470a6e3a3ad405561d6292211ae54e800b8
