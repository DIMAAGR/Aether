#!/bin/sh
# Compila o Native Probe (AET-065) com o Android NDK r28c para arm64-v8a.
# Uso: ANDROID_NDK_HOME=/caminho/do/ndk ./build.sh
set -eu

here=$(cd "$(dirname "$0")" && pwd)
. "$here/../ndk.sh"

build_elf "$here" 16384 probe.c libprobe.so \
    -DAETHER_PROBE_RESULT=42 -Wl,--version-script=exports.map
build_elf "$here" 16384 probe.c libprobe_control.so \
    -DAETHER_PROBE_RESULT=7 -Wl,--version-script=exports.map

cd "$here/build"
shasum -a 256 libprobe.so libprobe_control.so
