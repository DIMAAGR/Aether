#!/bin/sh
set -eu
cd "$(dirname "$0")/../../.."
. tests/fixtures/ndk.sh
out=target/differential/framework-probe
mkdir -p "$out"
stage=$(mktemp -d "$out/.classloader.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
# Reuse only the pinned sources and link inputs needed before SystemServer.main.
python3 - "$stage" <<'PY'
import json
from pathlib import Path
import sys
import tarfile

sys.path.insert(0, 'tests/support')
from artifacts import Store, sha256_file

recipe = json.loads(Path('tests/differential/window-manager-link.json').read_text())
archive = Store().object_path(recipe['input_sha256'])
if sha256_file(archive) != recipe['input_sha256']:
    raise ValueError('WindowManager inputs digest mismatch')
with tarfile.open(archive, 'r:gz') as bundle:
    for item in bundle:
        name = item.name.removeprefix('target/differential/')
        if name.startswith(('framework-probe/upstream/include/nativehelper/',
                            'aet-029/upstream/system-logging/liblog/include/')) or name in (
                'framework-probe/upstream/jni_wrappers.h',
                'framework-probe/upstream/nativeloader/native_loader.h',
                'aet-030/native-server/class-loader-factory.cpp',
                'art/high-heap-apex/files/apex/com.android.art/lib64/libnativeloader.so',
                'art/high-heap-apex/files/apex/com.android.art/lib64/libnativehelper.so',
                'art/high-heap-apex/files/system/lib64/liblog.so'):
            bundle.extract(item, sys.argv[1], filter='data')
PY
root="$stage/target/differential"
art="$root/art/high-heap-apex/files"
"$ndk_bin/clang++" --target=aarch64-linux-android35 -std=c++20 -O2 -fPIC -shared \
    -ffixed-x18 -fno-rtti -fno-exceptions -nostdlib++ \
    -I"$root/framework-probe/upstream" -I"$root/framework-probe/upstream/include" \
    -I"$root/aet-029/upstream/system-logging/liblog/include" \
    -Wl,-z,defs,-z,now,-z,max-page-size=16384,--build-id=sha1,-soname,libaether_classloader.so \
    tests/fixtures/framework-probe/register_classloader.cpp \
    "$root/aet-030/native-server/class-loader-factory.cpp" \
    "$art/apex/com.android.art/lib64/libnativeloader.so" \
    "$art/apex/com.android.art/lib64/libnativehelper.so" "$art/system/lib64/liblog.so" \
    -o "$stage/libaether_classloader.so"
"$ndk_bin/llvm-readelf" -lW "$stage/libaether_classloader.so"
mv "$stage/libaether_classloader.so" "$out/"
shasum -a 256 "$out/libaether_classloader.so"
