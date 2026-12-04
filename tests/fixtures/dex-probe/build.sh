#!/bin/sh
# Compila a mesma classe para o Android de referência e para o runner Aether.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}
out="$here/build"
work=$(mktemp -d "${TMPDIR:-/tmp}/aether-dex.XXXXXXXX")
trap 'rm -rf "$work"' EXIT HUP INT TERM

javac --release 11 -d "$work" "$here/DexProbe.java"
"$sdk/build-tools/36.1.0/d8" --debug --min-api 35 --output "$work" "$work/DexProbe.class"

mkdir -p "$out"
cp "$work/classes.dex" "$out/classes.dex"
