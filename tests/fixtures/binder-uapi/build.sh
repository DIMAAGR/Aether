#!/bin/sh
set -eu
cd "$(dirname "$0")/../../.."
. tests/fixtures/ndk.sh
work=target/differential/aet-029/uapi
mkdir -p "$work"
if [ "${1:-}" = --visual-reader ]; then
    "$ndk_bin/clang" --target=aarch64-linux-android35 -O2 -fPIE -pie -Wall -Wextra -Werror \
        -DAETHER_VISUAL_READER -Wl,-z,now,-z,max-page-size=16384,--build-id=sha1 \
        tests/fixtures/binder-uapi/probe.c -o "$work/visual-reader"
    shasum -a 256 "$work/visual-reader"
    exit 0
fi
if [ "${1:-}" = --surface ]; then
    "$ndk_bin/clang" --target=aarch64-linux-android35 -O2 -fPIE -pie -Wall -Wextra -Werror \
        -DAETHER_SURFACE_PROBE -Wl,-z,now,-z,max-page-size=16384,--build-id=sha1 \
        tests/fixtures/binder-uapi/probe.c -o "$work/surface-probe"
    shasum -a 256 "$work/surface-probe"
    exit 0
fi
"$ndk_bin/clang" --target=aarch64-linux-android35 -O2 -fPIE -pie -Wall -Wextra -Werror \
    -Wl,-z,now,-z,max-page-size=16384,--build-id=sha1 \
    tests/fixtures/binder-uapi/probe.c -o "$work/probe"
shasum -a 256 "$work/probe"
"$ndk_bin/clang" --target=aarch64-linux-android35 -O2 -fPIE -pie -Wall -Wextra -Werror \
    -DAETHER_PACKAGE_BOOT_READER -Wl,-z,now,-z,max-page-size=16384,--build-id=sha1 \
    tests/fixtures/binder-uapi/probe.c -o "$work/package-reader"
shasum -a 256 "$work/package-reader"
"$ndk_bin/clang" --target=aarch64-linux-android35 -O2 -fPIE -pie -Wall -Wextra -Werror \
    -Wl,-z,now,-z,max-page-size=16384,--build-id=sha1 \
    tests/fixtures/binder-uapi/service_provider.c -lbinder_ndk -o "$work/service-provider"
shasum -a 256 "$work/service-provider"
