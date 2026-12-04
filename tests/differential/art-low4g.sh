#!/bin/sh
# Executa a prova de endereços abaixo de 4 GiB em processos descartáveis.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
src="$root/tests/fixtures/dex-probe/low_address.c"
out="$root/target/differential/art/low-address"
guest=/data/local/tmp/aether-diff/m03-low-address
sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}
mkdir -p "$out"

sw_vers
uname -m
uname -r
xcrun clang -Wall -Wextra "$src" -o "$out/default"
xcrun clang -Wall -Wextra "$src" -Wl,-pagezero_size,0x4000 -o "$out/small-pagezero"
xcrun clang -Wall -Wextra -mmacosx-version-min=12 "$src" \
    -Wl,-pagezero_size,0x4000 -o "$out/small-pagezero-macos12"
for binary in "$out/default" "$out/small-pagezero" "$out/small-pagezero-macos12"; do
    printf '\nMach-O %s\n' "${binary##*/}"
    xcrun otool -l "$binary" | awk '/segname __PAGEZERO/{print; getline; print; getline; print}'
    codesign --verify --strict "$binary"
    echo "codesign --verify --strict: status 0"
    codesign -dv "$binary" 2>&1 | sed -n '/^Signature=/p'
    python3 - "$binary" <<'PY'
import subprocess
import sys

child = subprocess.run(sys.argv[1:], check=False, capture_output=True, text=True)
print(child.stdout, end="")
print(child.stderr, end="")
print(f"processo: status={child.returncode}")
PY
done

"$here/reference.sh" check
serial=$("$here/reference.sh" serial)
. "$root/tests/fixtures/ndk.sh"
"$ndk_bin/clang" --target="aarch64-linux-android$API_LEVEL" -Wall -Wextra \
    -Wl,-z,max-page-size=16384 "$src" -o "$out/android"
"$sdk/platform-tools/adb" -s "$serial" push "$out/android" "$guest" >&2
printf '\nELF Android\n'
"$sdk/platform-tools/adb" -s "$serial" shell "chmod 755 '$guest' && '$guest'"
