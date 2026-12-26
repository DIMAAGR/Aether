#!/bin/sh
set -eu
# The installer ships this binary, and it accepts macOS 14.
export MACOSX_DEPLOYMENT_TARGET=14.0
cd "$(dirname "$0")/../../.."
sdk=${ANDROID_HOME:-$HOME/Library/Android/sdk}
angle=$sdk/emulator/lib64/gles_angle
inc=$sdk/ndk/29.0.14033849/toolchains/llvm/prebuilt/darwin-x86_64/sysroot/usr/include
work=$(mktemp -d "${TMPDIR:-/tmp}/aether-angle.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
for headers in EGL GLES2 GLES3 KHR; do ln -s "$inc/$headers" "$work/$headers"; done
python3 tests/fixtures/egl_probe/generate.py "$inc/GLES3/gl3.h" "$inc/GLES/gl.h" "$work"
xcrun clang -O2 -Wall -Wextra -Werror -Wno-deprecated-declarations -framework CoreFoundation -framework IOSurface -I"$work" tests/differential/host/angle_display.c -o "$work/test"
if [ "${1:-}" = build ]; then
    mkdir -p essentials/graphics
    mv "$work/test" essentials/graphics/angle_display
    exit 0
fi
gles_stream() {
    # The Android driver itself, compiled for the host.
    xcrun clang -O2 -Wall -Wextra -Werror -I"$work" -Itests/differential/host -Itests/differential/host/window \
        tests/differential/host/gles_stream.c -o "$work/gles_stream"
    "$work/gles_stream" "$PWD/essentials/graphics/angle_display" "$angle" "$@"
}
if [ "${1:-}" = stream ]; then
    gles_stream
    # The same frames with the program directory of an app: filled, reused,
    # and with every entry damaged.
    mkdir "$work/programs"
    PROGRAMS=$(cd "$work/programs" && pwd -P)
    export PROGRAMS
    gles_stream
    entries=$(ls "$PROGRAMS")
    test -n "$entries"
    touch "$work/filled"
    gles_stream
    test "$(ls "$PROGRAMS")" = "$entries"
    test -z "$(find "$PROGRAMS" -type f -newer "$work/filled")"
    for entry in "$PROGRAMS"/*; do echo damaged > "$entry"; done
    gles_stream
    test -n "$(find "$PROGRAMS" -type f -size +1k)"
    # A directory reached through a link is refused.
    ln -s "$PROGRAMS" "$work/link"
    if PROGRAMS=$work/link gles_stream 2>/dev/null; then echo "linked directory accepted" >&2; exit 1; fi
    echo "programs: $(echo "$entries" | wc -l | tr -d ' ') kept, reused and relinked when damaged"
    exit
fi
if [ "${1:-}" = shared ]; then
    # The provider that ships, not the one just compiled.
    xcrun clang -O2 -Wall -Wextra -Werror -Wno-deprecated-declarations -framework CoreFoundation -framework IOSurface \
        -I"$work" tests/differential/host/shared_frames.c -o "$work/shared_frames"
    "$work/shared_frames" "$PWD/essentials/graphics/angle_display" "$angle" 0
    "$work/shared_frames" "$PWD/essentials/graphics/angle_display" "$angle" 4
    exit
fi
if [ "${1:-}" = bench ]; then
    # Builds the benchmark for graphics_bench.py, which runs it.
    xcrun clang -O2 -Wall -Wextra -Werror -Wno-deprecated-declarations -framework CoreFoundation -framework IOSurface \
        -I"$work" -Itests/differential/host/window tests/differential/host/graphics_bench.c -o "$2"
    exit
fi
if [ "${1:-}" = measure ]; then gles_stream 300; exit; fi
cd "$angle"
shasum -a 256 -c <<'SUM'
8cfac25908b0b6e0a708a4fbd3500243c08c8ade3af776ea74b03542d558eee2  libEGL.dylib
6793f51493ba9482014a1a6138e14ee2610a3f72944abd12aeb09d1c9234856d  libGLESv2.dylib
SUM
"$work/test"
