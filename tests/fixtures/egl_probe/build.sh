#!/bin/sh
# Builds the guest EGL/GLES driver and the generated half of its provider.
set -eu
cd "$(dirname "$0")/../../.."
toolchain=${ANDROID_HOME:-$HOME/Library/Android/sdk}/ndk/29.0.14033849/toolchains/llvm/prebuilt/darwin-x86_64
tools=$toolchain/bin
here=tests/fixtures/egl_probe
gen=essentials/graphics/gen
out=essentials/graphics/libGLES.so
mkdir -p "$gen"
python3 "$here/generate.py" "$toolchain/sysroot/usr/include/GLES3/gl3.h" \
    "$toolchain/sysroot/usr/include/GLES/gl.h" "$gen"
# Link stub with the vendor interface that the NDK library omits.
for name in ANativeWindow_dequeueBuffer ANativeWindow_queueBuffer ANativeWindow_cancelBuffer ANativeWindow_setUsage \
    ANativeWindow_setBuffersFormat \
    ANativeWindow_query ANativeWindowBuffer_getHardwareBuffer ANativeWindow_acquire ANativeWindow_release \
    AHardwareBuffer_acquire AHardwareBuffer_release AHardwareBuffer_describe AHardwareBuffer_lock AHardwareBuffer_unlock; do
    echo "void $name(void) {}"
done >"$gen/nativewindow.c"
"$tools/aarch64-linux-android35-clang" -shared -nostdlib -Wl,-soname,libnativewindow.so \
    -o "$gen/libnativewindow.so" "$gen/nativewindow.c"
"$tools/aarch64-linux-android35-clang" -std=gnu11 -Wall -Wextra -Werror -O2 -fPIC -shared -fvisibility=default \
    -I"$here" -I"$gen" -Wl,-z,max-page-size=16384,-z,relro,-z,now,-z,defs,-soname,libGLES.so \
    -o "$out" "$here/display.c" "$gen/libnativewindow.so"
shasum -a 256 "$out"
"$tools/llvm-readelf" -lW -d "$out"
