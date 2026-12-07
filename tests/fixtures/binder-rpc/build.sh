#!/bin/sh
set -eu
cd "$(dirname "$0")/../../.."
. tests/fixtures/ndk.sh

work=target/differential/aet-029/upstream
case "${1:-rpc}" in
    rpc) source=tests/fixtures/binder-rpc/probe.cpp; binary="$work/binder-rpc" ;;
    process-state)
        source=tests/fixtures/binder-uapi/process_state.cpp
        binary=target/differential/aet-029/uapi/process-state
        mkdir -p "$(dirname "$binary")"
        ;;
    *) echo "usage: $0 [rpc|process-state]" >&2; exit 2 ;;
esac
base_archive=target/differential/art/high-heap/aosp/libbase-pin.tar.gz
libs=target/differential/art/high-heap-apex/files/system/lib64

verify_checkout() {
    actual=$(git -C "$1" rev-parse HEAD)
    if [ "$actual" != "$2" ] || [ -n "$(git -C "$1" status --porcelain --untracked-files=no)" ]; then
        echo "erro: checkout AOSP divergente em $1 (esperado $2)" >&2
        exit 1
    fi
}

verify_checkout "$work/frameworks-native" f7274fca5e36082674740bc6c976f73c4578d009
verify_checkout "$work/system-core" fc7bc8c4bfb4c6095e34ea784509dae56f25b486
verify_checkout "$work/system-logging" 54d3fa266d2123c0b076c646fae60d049311052a
lock=tests/fixtures/dex-probe/art_high_heap/sources.lock
base_digest=$(awk '$1 == "libbase" { print $4 }' "$lock")
test "$(shasum -a 256 "$base_archive" | awk '{ print $1 }')" = "$base_digest"
for component in libbinder libutils libc++ liblog; do
    expected=$(awk -v file="/system/lib64/$component.so" '$2 == file { print $1 }' tests/differential/art.lock)
    test "$(shasum -a 256 "$libs/$component.so" | awk '{ print $1 }')" = "$expected"
done
base=$(mktemp -d "$work/libbase.XXXXXXXX")
trap 'rm -rf -- "$base"' EXIT
tar -xzf "$base_archive" -C "$base"

# The platform snapshot exports libc++ symbols in std::__1. Use the
# same namespace when compiling this fixture with the NDK headers.
mkdir -p "$work/platform-libcxx"
sed 's/^#define _LIBCPP_ABI_NAMESPACE __ndk1$/#define _LIBCPP_ABI_NAMESPACE __1/' \
    "$ndk/toolchains/llvm/prebuilt/darwin-x86_64/sysroot/usr/include/c++/v1/__config_site" \
    > "$work/platform-libcxx/__config_site"

"$ndk_bin/clang++" --target=aarch64-linux-android35 -std=c++20 -O2 -fPIE -pie \
    -fno-rtti -nostdlib++ -D__ANDROID_VNDK__ -I"$work/platform-libcxx" \
    -I"$work/frameworks-native/libs/binder/include" \
    -I"$work/system-core/libutils/include" -I"$work/system-core/libutils/binder/include" \
    -I"$work/system-core/libcutils/include" -I"$work/system-logging/liblog/include" \
    -I"$base/include" -Wl,-z,now,-z,max-page-size=16384,--build-id=sha1 \
    "$source" "$libs/libbinder.so" "$libs/libutils.so" \
    "$libs/libc++.so" "$libs/liblog.so" -o "$binary"
shasum -a 256 "$binary"
