#!/bin/sh
set -eu
here=$(cd "$(dirname "$0")" && pwd)
. "$here/../ndk.sh"
cd "$here/build"
shasum -a 256 -c <<'HASHES'
1630463c6d2f4eafc748cbdcd888197e63ef2ce7e7eba0bd7f2b5ef05c352eda  libaether_import.so
f31bb4b71df5c297788ae56c72fbf0f55f5ec991340fb5fce79b7adb46dcac71  libaether_provider.so
HASHES
"$ndk_bin/llvm-readelf" -d libaether_import.so | grep -F 'Shared library: [libaether_provider.so]'
"$ndk_bin/llvm-readelf" -rW libaether_import.so | grep 'R_AARCH64_ABS64 .* aether_scale + 0'
