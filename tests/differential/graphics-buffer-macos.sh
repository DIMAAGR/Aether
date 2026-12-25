#!/bin/sh
# Host capabilities only. This does not run libui or communicate with Android.
set -eu
cd "$(dirname "$0")/../.."
mkdir -p target/differential
xcrun clang -fobjc-arc -Wall -Wextra -Werror -framework Foundation -framework Metal \
    -framework IOSurface tests/fixtures/graphics-buffer/iosurface.m \
    -o essentials/probes/iosurface-probe
essentials/probes/iosurface-probe
xcrun clang -Wall -Wextra -Werror -framework CoreFoundation -framework IOSurface \
    tests/fixtures/graphics-buffer/frame_reader.c \
    -o essentials/probes/frame-reader-probe
essentials/probes/frame-reader-probe
