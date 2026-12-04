#!/bin/sh
set -eu
here=$(cd "$(dirname "$0")" && pwd)
. "$here/../ndk.sh"
build_elf "$here" 16384 abi.c libaether_abi.so state.S
