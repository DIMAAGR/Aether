#!/bin/sh
set -eu
here=$(cd "$(dirname "$0")" && pwd)
. "$here/../ndk.sh"
cd "$here"
mkdir -p build
set -- -std=c11 -O2 -Wall -Wextra -Werror -ffixed-x18 threads.c window.S
xcrun clang -arch arm64 -D_DARWIN_C_SOURCE "$@" -o build/mac
"$ndk_bin/clang" --target=aarch64-linux-android35 -D_DEFAULT_SOURCE \
    -Wl,-z,max-page-size=16384 "$@" -o build/android
xcrun clang -arch arm64 -D_DARWIN_C_SOURCE -DAETHER_LIBRARY -dynamiclib "$@" -o build/libwindow.dylib
