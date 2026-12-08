#!/bin/sh
# Select only the scalar RGB-space objects used by Android's ColorSpace.Rgb.
set -eu
. tests/fixtures/ndk.sh
work=$1
src=target/differential/aet-030/skia-color
revision=0fe593a9a878f410a1d6a09a434b29a26d3eb853
if [ ! -d "$src/.git" ]; then
    mkdir -p "$src"
    git -C "$src" init -q
    git -C "$src" remote add origin https://android.googlesource.com/platform/external/skia
fi
if ! git -C "$src" cat-file -e "$revision^{commit}" 2>/dev/null; then
    git -C "$src" fetch --depth=1 --filter=blob:none origin "$revision"
fi
if ! git -C "$src" rev-parse --verify HEAD >/dev/null 2>&1; then
    git -C "$src" sparse-checkout set --no-cone '/android/include/config/' '/include/' '/src/core/SkColorSpace*' '/src/core/SkChecksum*' '/src/base/' '/modules/skcms/' '/LICENSE'
    git -C "$src" checkout --detach "$revision"
fi
test "$(git -C "$src" rev-parse HEAD)" = "$revision"
test -z "$(git -C "$src" status --porcelain --untracked-files=all)"
out="$work/color-space"
mkdir -p "$out"
for unit in src/core/SkColorSpace.cpp src/core/SkChecksum.cpp modules/skcms/skcms.cc; do
    name=${unit##*/}
    "$ndk_bin/clang++" --target=aarch64-linux-android35 -std=c++20 -O2 -DNDEBUG \
        -ffixed-x18 -fPIC -fno-exceptions -fno-rtti -fvisibility=hidden \
        -ffunction-sections -fdata-sections -I"$work/platform-libcxx" -I"$src" -I"$src/android" -I"$src/include/config" \
        -c "$src/$unit" -o "$out/${name%.*}.o"
done
