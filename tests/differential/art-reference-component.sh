#!/bin/sh
# Compila os componentes reais do ART e compara seu ELF nos dois runtimes.
set -eu
cd "$(dirname "$0")/../.."
root=$(pwd)
src="$root/tests/fixtures/dex-probe/art_high_heap"
out="$root/target/differential/art/high-heap/variant"
cache="$out/archives"
mkdir -p "$cache"
work=$(mktemp -d "$out/build.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
trap 'exit 1' HUP INT TERM

while read -r directory repository revision digest; do
    case "$directory" in ''|\#*) continue ;; esac
    archive="$cache/$directory.tar.gz"
    record=$(shasum -a 256 "$archive" 2>/dev/null || :)
    if [ "${record%% *}" != "$digest" ]; then
        curl -fsSL --retry 2 --max-time 90 \
            "https://android.googlesource.com/platform/$repository/+archive/$revision.tar.gz" \
            -o "$work/download.tar.gz"
        printf '%s  %s\n' "$digest" "$work/download.tar.gz" | shasum -a 256 -c -
        mv "$work/download.tar.gz" "$archive"
    fi
    mkdir -p "$work/$directory"
    tar -xzf "$archive" -C "$work/$directory"
done < "$src/sources.lock"

git -C "$work/art" init -q
for patch in "$src"/000*.patch; do
    git -C "$work/art" apply --whitespace=error-all "$patch"
done

. tests/fixtures/ndk.sh
set -- --target="aarch64-linux-android$API_LEVEL" -std=c++20 -DNDEBUG -DART_AETHER_HIGH_HEAP \
    -DART_BASE_ADDRESS=0x70000000 -DART_PAGE_SIZE_AGNOSTIC -Wno-invalid-offsetof \
    -DART_STACK_OVERFLOW_GAP_arm=16384 -DART_STACK_OVERFLOW_GAP_arm64=16384 \
    -DART_STACK_OVERFLOW_GAP_riscv64=16384 -DART_STACK_OVERFLOW_GAP_x86=16384 \
    -DART_STACK_OVERFLOW_GAP_x86_64=20480 \
    -I "$work/art/libartbase" -I "$work/art/runtime" -I "$work/art/libdexfile" \
    -I "$work/libbase/include" -I "$work/fmtlib/include" -I "$work/tinyxml2" \
    -I "$work/bionic/libc/platform" -I "$work/bionic/libc/private"
"$ndk_bin/clang++" "$@" -fsyntax-only "$work/art/libartbase/base/mem_map.cc"
for unit in gc/heap.cc class_table.cc interpreter/interpreter_common.cc interpreter/unstarted_runtime.cc; do
    "$ndk_bin/clang++" "$@" -DART_DEFAULT_GC_TYPE_IS_SS=1 -DART_USE_CXX_INTERPRETER=1 \
        -I "$work/art/libartpalette/include" -I "$work/dlmalloc" \
        -I "$work/libnativehelper/header_only_include" -fsyntax-only "$work/art/runtime/$unit"
done
"$ndk_bin/clang++" "$@" -O2 -fno-exceptions -fno-rtti -nostdlib++ \
    -Wl,-z,max-page-size=16384 "$src/reference_probe.cc" \
    "$work/art/libartbase/base/aether_heap_arena.cc" -o "$work/art-reference-probe"
elf="$out/art-reference-probe"
mv "$work/art-reference-probe" "$elf"
digest=$(shasum -a 256 "$elf")
digest=${digest%% *}
test "$digest" = fb513b7b6c994c9a6567c0646ae118bf018a2e5e7114a1969641a06d71f942de

"$ndk_bin/llvm-readelf" -hlWd "$elf" > "$out/art-reference-probe.elf.txt"
grep -q 'Machine:.*AArch64' "$out/art-reference-probe.elf.txt"
awk '$1 == "LOAD" { n++; if ($NF != "0x4000") bad=1 } END { exit(n && !bad ? 0 : 1) }' "$out/art-reference-probe.elf.txt"
"$ndk_bin/llvm-objdump" -d --disassemble-symbols=aether_decode_root "$elf" > "$out/decode.asm"
grep -Eq 'add[[:space:]].*uxtw' "$out/decode.asm"
if grep -Eq '[[:space:]](bl|blr|svc)[[:space:]]' "$out/decode.asm"; then
    echo 'a descompressão deixou de ser local' >&2
    exit 1
fi
"$ndk_bin/llvm-objdump" -d "$elf" > "$work/probe.asm"
if grep -Eq '\b(svc|tpidr_el0|[xw]18)\b' "$work/probe.asm"; then
    echo 'o ELF da prova requer nova auditoria de ABI' >&2
    exit 1
fi

tests/differential/reference.sh check
serial=$(tests/differential/reference.sh serial)
guest=/data/local/tmp/aether-diff/art-reference-probe
adb="$sdk_root/platform-tools/adb"
"$adb" -s "$serial" shell "mkdir -p '${guest%/*}'"
"$adb" -s "$serial" push "$elf" "$guest"
guest_digest=$("$adb" -s "$serial" shell "sha256sum '$guest'")
test "${guest_digest%% *}" = "$digest"
"$adb" -s "$serial" shell "chmod 755 '$guest' && timeout -k 2 15 '$guest'" > "$out/android.stdout"

if [ ! -f target/differential/bionic/files/manifest.txt ]; then
    tests/differential/run.sh --no-start entry_bionic
fi
cargo test --locked --release --test differential --no-run --message-format=json > "$work/driver.json"
driver=$(python3 -c 'import json,sys
print(next(row["executable"] for row in map(json.loads, sys.stdin)
           if row.get("executable") and row["target"]["name"] == "differential"))' < "$work/driver.json")
"$driver" linux-launch art-reference > "$out/macos.stdout" 2> "$out/macos.stderr"
grep -Fxq "sha256: $digest" "$out/macos.stdout"
grep -Fxq 'linux: exit_group=0' "$out/macos.stderr"
expected='ART reference probe: root, poison, forwarding, CAS, reclaim = 42'
printf '%s\n' "$expected" | cmp - "$out/android.stdout"
grep -Fx "$expected" "$out/macos.stdout"
printf 'mesmo ELF e status 0 nos dois ambientes: %s\n' "$digest"
