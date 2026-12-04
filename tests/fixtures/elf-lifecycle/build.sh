#!/bin/sh
set -eu
here=$(cd "$(dirname "$0")" && pwd)
. "$here/../ndk.sh"
build_elf "$here" 16384 provider.c libaether_provider.so -Wl,-z,relro
build_elf "$here" 16384 consumer.c libaether_lifecycle.so -Wl,-z,relro \
    '-Wl,-rpath,$ORIGIN' -Lbuild -Wl,--no-as-needed -laether_provider
