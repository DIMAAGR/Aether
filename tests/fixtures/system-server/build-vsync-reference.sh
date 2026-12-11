#!/bin/sh
# Reuse the checked AOSP headers that the InputManager fixture stages.
set -eu
cd "$(dirname "$0")/../../.."
. tests/fixtures/ndk.sh

work=target/differential/aet-030-input-upstream
native=target/differential/aet-029/upstream/frameworks-native
core=target/differential/aet-029/upstream/system-core
log=target/differential/aet-029/upstream/system-logging
base=target/differential/aet-030-hint-upstream/libbase
images=target/differential/art/high-heap-apex/files/system/lib64
gui=target/differential/aet-030-sensor-upstream/assets/libgui.so
libcxx=target/differential/bionic/files/system/lib64/libc++.so

test "$(git -C "$native" rev-parse HEAD)" = f7274fca5e36082674740bc6c976f73c4578d009
printf '%s  %s\n' \
    2876f975d94f730ec3b94b7e42bb5a4bf8e32f806c4a00999cbcb62328ce61b7 "$gui" \
    f231ef8701b9ae7e2571be5d95568228aaf58934fa778f3811b70f204c08e1e5 "$images/libutils.so" \
    794eb8fafd7be35da3725e9ec0b15189c6f4f2544f5b78afd8a647dde5b69195 "$libcxx" | shasum -a 256 -c

"$ndk_bin/clang++" --target=aarch64-linux-android35 -std=c++20 -O2 -fPIC \
    -fno-rtti -fno-exceptions -ffixed-x18 -ffunction-sections -fdata-sections \
    -I"$work/platform-libcxx" -I"$work/include" -I"$native/include" -I"$native/libs/gui/include" \
    -I"$native/libs/ui/include" -I"$native/libs/math/include" -I"$native/libs/arect/include" \
    -I"$native/libs/nativebase/include" -I"$native/libs/nativewindow/include" \
    -I"$native/libs/ftl/include" -I"$native/libs/binder/include" \
    -I"$native/libs/binder/ndk/include_cpp" -I"$core/libutils/include" \
    -I"$core/libutils/binder/include" -I"$core/libcutils/include" -I"$core/libsystem/include" \
    -I"$log/liblog/include" -I"$base/include" \
    -Itarget/differential/aet-030/native-server/power-stats-headers \
    -c tests/fixtures/system-server/vsync_reference.cpp -o "$work/vsync_reference.o"
"$ndk_bin/clang++" --target=aarch64-linux-android35 -nostdlib++ -pie \
    -Wl,-z,now,-z,max-page-size=16384,--build-id=sha1 \
    "$work/vsync_reference.o" "$gui" "$images/libutils.so" "$libcxx" -o "$work/vsync-reference"
shasum -a 256 "$work/vsync-reference"
