#!/bin/sh
# Build the BoringSSL control with the upstream FIPS integrity generation.
set -eu
cd "$(dirname "$0")/../../.."
. tests/fixtures/ndk.sh

[ "$#" -eq 1 ] || { echo "usage: $0 WORK_DIRECTORY" >&2; exit 2; }
work=$(cd "$1" && pwd)
src="$work/boringssl-upstream"
aosp="$work/boringssl"
go="$work/go/bin/go"

test "$(git -C "$aosp" rev-parse HEAD)" = 23a87e389eb925678c6766f7d0fcd189c2f9303c
revision=$(cat "$aosp/BORINGSSL_REVISION")
test "$revision" = 4d50a595b49a2e7b7017060a4d402c4ee9fe28a2
test "$(git -C "$src" rev-parse HEAD)" = "$revision"
for tree in "$aosp" "$src"; do
    test -z "$(git -C "$tree" status --porcelain --untracked-files=no)"
done
for file in crypto/fipsmodule/bcm.c crypto/fipsmodule/fips_shared.lds util/fipstools/inject_hash/inject_hash.go; do
    cmp "$src/$file" "$aosp/src/$file"
done
test "$("$go" version)" = 'go version go1.26.4 darwin/arm64'

# CMake invokes the upstream Go tool from the build tree. Resolve its module
# through an isolated workspace without editing the pinned source.
export GOTOOLCHAIN=local GOMODCACHE="$work/go-mod" GOCACHE="$work/go-cache"
workspace=$(mktemp -d "$work/go-workspace.XXXXXXXX")
trap 'rm -rf "$workspace"' EXIT
(cd "$workspace" && GOWORK=off "$go" work init "$src")
export GOWORK="$workspace/go.work"

build="$work/fips-build"
flags="-ffixed-x18 -fstack-protector-strong -mstack-protector-guard=global -DBORINGSSL_ANDROID_SYSTEM"
flags="$flags -ffile-prefix-map=$src=/boringssl"
cmake -S "$src" -B "$build" -G "Unix Makefiles" \
    -DCMAKE_TOOLCHAIN_FILE="$ndk/build/cmake/android.toolchain.cmake" \
    -DANDROID_ABI=arm64-v8a -DANDROID_PLATFORM=android-35 -DANDROID_STL=c++_shared \
    -DFIPS=1 -DBUILD_SHARED_LIBS=ON -DCMAKE_BUILD_TYPE=Release \
    -DGO_EXECUTABLE="$go" -DCMAKE_C_FLAGS="$flags" -DCMAKE_CXX_FLAGS="$flags" \
    -DCMAKE_SHARED_LINKER_FLAGS="-Wl,-z,now,-z,max-page-size=16384,-Bsymbolic,--build-id=none"
cmake --build "$build" --target crypto --parallel 4

# Preserve the linked input and remove only debug metadata from the diagnostic
# copy. Verify that neither the executable bytes nor the read-only data move.
artifact="$work/hosted-libcrypto.so"
"$ndk_bin/llvm-strip" --strip-debug -o "$artifact" "$build/libcrypto.so"
for section in text rodata; do
    "$ndk_bin/llvm-objcopy" --dump-section ".$section=$workspace/original" \
        "$build/libcrypto.so" "$workspace/original.elf"
    "$ndk_bin/llvm-objcopy" --dump-section ".$section=$workspace/stripped" \
        "$artifact" "$workspace/stripped.elf"
    cmp "$workspace/original" "$workspace/stripped"
done
shasum -a 256 "$build/libcrypto.so" "$artifact"
