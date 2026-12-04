#!/bin/sh
set -eu
here=$(cd "$(dirname "$0")" && pwd)
. "$here/../ndk.sh"
build_elf "$here" 16384 chain.c libaether_scs_control.so -ffixed-x18
build_elf "$here" 16384 chain.c libaether_scs.so -ffixed-x18 -fsanitize=shadow-call-stack
