#!/bin/sh
# Host capabilities only. This does not run libui or communicate with Android.
set -eu
cd "$(dirname "$0")/../.."
mkdir -p target/differential
xcrun clang -fobjc-arc -Wall -Wextra -Werror -framework Foundation -framework Metal \
    -framework IOSurface tests/fixtures/graphics-buffer/iosurface.m \
    -o target/differential/iosurface-probe
target/differential/iosurface-probe
xcrun clang -Wall -Wextra -Werror tests/fixtures/graphics-buffer/frame_reader.c \
    -o target/differential/frame-reader-probe
target/differential/frame-reader-probe
