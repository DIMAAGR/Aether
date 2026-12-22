#!/bin/sh
set -eu
cd "$(dirname "$0")/../../.."
sdk=${ANDROID_HOME:-$HOME/Library/Android/sdk}
angle=$sdk/emulator/lib64/gles_angle
inc=$sdk/ndk/29.0.14033849/toolchains/llvm/prebuilt/darwin-x86_64/sysroot/usr/include
work=$(mktemp -d "${TMPDIR:-/tmp}/aether-angle.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
for headers in EGL GLES2 GLES3 KHR; do ln -s "$inc/$headers" "$work/$headers"; done
python3 tests/fixtures/egl_probe/generate.py "$inc/GLES3/gl3.h" "$work"
xcrun clang -O2 -Wall -Wextra -Werror -Wno-deprecated-declarations -I"$work" tests/differential/host/angle_display.c -o "$work/test"
if [ "${1:-}" = build ]; then
    mkdir -p target/m05-egl
    mv "$work/test" target/m05-egl/angle_display
    exit 0
fi
gles_stream() {
    # The Android driver itself, compiled for the host.
    xcrun clang -O2 -Wall -Wextra -Werror -I"$work" -Itests/differential/host -Itests/differential/host/window \
        tests/differential/host/gles_stream.c -o "$work/gles_stream"
    "$work/gles_stream" "$PWD/target/m05-egl/angle_display" "$angle" "$@"
}
if [ "${1:-}" = stream ]; then gles_stream; exit; fi
if [ "${1:-}" = measure ]; then gles_stream 300; exit; fi
cd "$angle"
shasum -a 256 -c <<'SUM'
8cfac25908b0b6e0a708a4fbd3500243c08c8ade3af776ea74b03542d558eee2  libEGL.dylib
6793f51493ba9482014a1a6138e14ee2610a3f72944abd12aeb09d1c9234856d  libGLESv2.dylib
SUM
"$work/test"
