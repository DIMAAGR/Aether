#!/bin/sh
set -eu
cd "$(dirname "$0")/../../.."
. tests/fixtures/ndk.sh
[ "$#" -eq 1 ] || { echo "usage: $0 FRAMEWORK_ASSETS" >&2; exit 2; }
[ -d "$1" ] || { echo "missing framework assets: $1" >&2; exit 2; }
aether_out="$1/libandroid_servers-selective.so"
aether_work=target/differential/aet-030/native-server
aether_upstream=target/differential/framework-probe/upstream
aether_bionic=target/differential/art/high-heap/aosp/bionic/libc/platform
aether_images=target/differential/art/high-heap-apex/files
mkdir -p "$aether_work" "$aether_upstream"
aether_source="$aether_upstream/com_android_server_SystemServer.cpp"
if [ ! -s "$aether_source" ]; then
    curl -fsSL 'https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/services/core/jni/com_android_server_SystemServer.cpp?format=TEXT' > "$aether_work/system-server.b64"
    base64 -D -i "$aether_work/system-server.b64" -o "$aether_source"
fi
test "$(shasum -a 256 "$aether_source" | cut -d ' ' -f1)" = ca8f71a16957244ff664799ac6ea3f7e937856db8610d85ef66087f341c3db85
test "$(shasum -a 256 "$aether_bionic/bionic/malloc.h" | cut -d ' ' -f1)" = 721f679a80c5f3ffd3c2d56aae050bfa0add32be773d066f11225641f08264a1
for aether_lib in /apex/com.android.runtime/lib64/bionic/libc.so \
                  /apex/com.android.art/lib64/libnativehelper.so /system/lib64/liblog.so; do
    aether_pin=$(awk -v path="$aether_lib" '$2 == path { print $1 }' tests/differential/art.lock)
    test "$(shasum -a 256 "$aether_images$aether_lib" | cut -d ' ' -f1)" = "$aether_pin"
done
sed -n -e '1,/^[[:space:]]*\*\//p' \
    -e '/^static void android_server_SystemServer_initZygoteChildHeapProfiling(/,/^}/p' \
    "$aether_source" > "$aether_work/heap-init.inc"
"$ndk_bin/clang++" --target=aarch64-linux-android35 -std=c++20 -O2 -fPIC -shared \
    -ffixed-x18 -fno-rtti -fno-exceptions -nostdlib++ \
    -I"$aether_work" -isystem "$aether_bionic" -I"$aether_upstream/include" \
    -Wl,-z,defs,-z,now,-z,max-page-size=16384,--build-id=sha1,-soname,libandroid_servers.so \
    tests/fixtures/system-server/register_native.cpp \
    "$aether_images/apex/com.android.runtime/lib64/bionic/libc.so" \
    "$aether_images/apex/com.android.art/lib64/libnativehelper.so" \
    "$aether_images/system/lib64/liblog.so" \
    -o "$aether_out"
shasum -a 256 "$aether_out"
