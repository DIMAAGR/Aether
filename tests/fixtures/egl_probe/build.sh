#!/bin/sh
set -eu
cd "$(dirname "$0")/../../.."
tools=${ANDROID_HOME:-$HOME/Library/Android/sdk}/ndk/29.0.14033849/toolchains/llvm/prebuilt/darwin-x86_64/bin
out=target/m05-egl/libGLES.so
mkdir -p target/m05-egl
"$tools/aarch64-linux-android35-clang" -std=gnu11 -Wall -Wextra -Werror -O2 -fPIC -shared \
    -Wl,-z,max-page-size=16384,-z,relro,-z,now,-soname,libGLES.so -o "$out" tests/fixtures/egl_probe/display.c
shasum -a 256 "$out"
"$tools/llvm-readelf" -lW -d "$out"
"$tools/llvm-objdump" -d "$out"
