#!/bin/sh
# Builds the Android runtime integration libraries of the hosted processes
# (ADR 080, AET-156). They hold no copy of frameworks/base: each one binds the
# process VM and calls registrations of the pinned libandroid_runtime.so.
#
# usage: build.sh <role>   role: server | activity | visual | queue | assets | classloader
# Inputs are read-only caches checked against inputs.lock:
#   AETHER_RUNTIME_FRAMEWORK  lib64 with libandroid_runtime.so and libhwui.so
#   AETHER_RUNTIME_SYSTEM     root of the pinned system libraries
#   AETHER_RUNTIME_ARCHIVE    directory of libbase-pin.tar.gz
#   AETHER_RUNTIME_HEADERS    directory of the system-core, system-logging and frameworks-native checkouts
set -eu
native=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$native/../../../../.." && pwd)
cd "$root"
role=${1:?role}
framework=${AETHER_RUNTIME_FRAMEWORK:-target/m05-window-manager/profile-final/system/lib64}
system=${AETHER_RUNTIME_SYSTEM:-target/differential/art/high-heap-apex/files}
archive=${AETHER_RUNTIME_ARCHIVE:-target/differential/art/high-heap/aosp}
headers=${AETHER_RUNTIME_HEADERS:-target/differential/aet-029/upstream}
out=target/android-runtime
lock="$native/inputs.lock"

ndk_version=$(awk '$1 == "ndk" { print $2 }' "$lock")
ndk=${ANDROID_NDK_HOME:-"${ANDROID_HOME:-$HOME/Library/Android/sdk}/ndk/$ndk_version"}
test "$(sed -n 's/^Pkg.Revision = //p' "$ndk/source.properties")" = "$ndk_version"
ndk_bin="$ndk/toolchains/llvm/prebuilt/darwin-x86_64/bin"

input() {
    case "$1" in
        framework:*) echo "$framework/${1#framework:}" ;;
        system:*) echo "$system${1#system:}" ;;
        archive:*) echo "$archive/${1#archive:}" ;;
        headers:*) echo "$headers/${1#headers:}" ;;
    esac
}
while read -r kind pin path; do
    case "$kind" in
        file) test "$(shasum -a 256 "$(input "$path")" | cut -d ' ' -f 1)" = "$pin" ;;
        git)
            checkout=$(input "$path")
            test "$(git -C "$checkout" rev-parse HEAD)" = "$pin"
            test -z "$(git -C "$checkout" status --porcelain --untracked-files=no)"
            ;;
    esac
done < "$lock"

mkdir -p "$out"
work=$(mktemp -d "$out/build.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
tar -xzf "$(input archive:libbase-pin.tar.gz)" -C "$work"
git -C "$(input headers:system-core)" archive --format=tar HEAD libsystem/include/system |
    tar -xf - -C "$work"
git -C "$(input headers:frameworks-native)" archive --format=tar HEAD \
    libs/binder/include libs/binderthreadstate/include | tar -xf - -C "$work"
# The platform libc++.so uses the __1 ABI namespace, not the NDK's __ndk1.
mkdir -p "$work/platform-libcxx"
sed 's/^#define _LIBCPP_ABI_NAMESPACE __ndk1$/#define _LIBCPP_ABI_NAMESPACE __1/' \
    "$ndk/toolchains/llvm/prebuilt/darwin-x86_64/sysroot/usr/include/c++/v1/__config_site" \
    > "$work/platform-libcxx/__config_site"

runtime=$(input framework:libandroid_runtime.so)
case "$role" in
    server)
        soname=libaether_framework_binder.so
        set -- "$native/runtime.cpp" -DAETHER_THREAD_POOL -DAETHER_START_REG "$(input system:/system/lib64/libbinder.so)"
        ;;
    activity | visual)
        soname=libaether_framework_binder.so
        set -- "$native/runtime.cpp" -DAETHER_THREAD_POOL -DAETHER_ACTIVITY \
            "$(input framework:libhwui.so)" "$(input system:/system/lib64/libbinder.so)"
        if [ "$role" = visual ]; then set -- "$@" -DAETHER_VISUAL; fi
        ;;
    queue) soname=libaether_framework_queue.so; set -- "$native/queue.cpp" ;;
    assets) soname=libaether_framework_asset_manager.so; set -- "$native/assets.cpp" ;;
    classloader) soname=libaether_classloader.so; set -- "$native/classloader.cpp" ;;
    *) echo "unknown role: $role" >&2; exit 2 ;;
esac
output="$out/libaether_runtime_$role.so"

"$ndk_bin/clang++" --target=aarch64-linux-android35 -std=c++20 -O2 -fPIC -shared \
    -ffixed-x18 -fno-rtti -fno-exceptions -nostdlib++ -D__ANDROID_VNDK__ \
    -I"$work/platform-libcxx" -I"$native" \
    -I"$(input headers:system-core)/libutils/include" \
    -I"$(input headers:system-core)/libutils/binder/include" \
    -I"$(input headers:system-core)/libcutils/include" \
    -I"$(input headers:system-logging)/liblog/include" \
    -I"$work/include" -I"$work/libsystem/include" \
    -I"$work/libs/binder/include" -I"$work/libs/binderthreadstate/include" \
    -Wl,-z,defs,-z,now,-z,max-page-size=16384,--build-id=sha1,--as-needed \
    -Wl,-soname,"$soname" "$@" "$runtime" \
    "$(input system:/system/lib64/libbase.so)" "$(input system:/system/lib64/libcutils.so)" \
    "$(input system:/system/lib64/libutils.so)" "$(input system:/system/lib64/liblog.so)" \
    "$(input system:/system/lib64/libc++.so)" \
    -o "$output"
shasum -a 256 "$output"
