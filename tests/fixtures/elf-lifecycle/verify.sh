#!/bin/sh
set -eu
here=$(cd "$(dirname "$0")" && pwd)
. "$here/../ndk.sh"
cd "$here/build"
shasum -a 256 -c <<'HASHES'
4582a27c48d3b039b2937d1540813e0bed00e469a565c50efcda013ce69b37e2  libaether_lifecycle.so
0f0d0c5ccc4160fb9ab332e8dbc134371eabe98f1cf6eb408dd3f64e81f13538  libaether_provider.so
HASHES
"$ndk_bin/llvm-readelf" -d libaether_lifecycle.so | grep -F 'Shared library: [libaether_provider.so]'
"$ndk_bin/llvm-readelf" -d libaether_lifecycle.so | grep -E 'INIT_ARRAYSZ\) +16 '
"$ndk_bin/llvm-readelf" -d libaether_lifecycle.so | grep -E 'FINI_ARRAYSZ\) +16 '
"$ndk_bin/llvm-readelf" -d libaether_provider.so | grep -E 'INIT_ARRAYSZ\) +8 '
