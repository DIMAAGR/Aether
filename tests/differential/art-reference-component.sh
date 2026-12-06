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
for unit in gc/heap.cc gc/space/space.cc class_table.cc interpreter/interpreter_common.cc interpreter/unstarted_runtime.cc; do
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

# Valida a origem do LOS com SpaceBitmap, MemMap e libbase do pin, sem mudar o ELF histórico.
# O unwinder vem do libc Bionic original, cujos sítios x18 o runner já inventaria.
set -- "$@" -DART_DEFAULT_GC_TYPE_IS_SS=1 -I "$work/libnativehelper/header_only_include"
mkdir -p "$work/bitmap"
for unit in "$src/bitmap_probe.cc" \
    "$work/art/runtime/gc/accounting/space_bitmap.cc" \
    "$work/art/libartbase/base/aether_heap_arena.cc" \
    "$work/art/libartbase/base/mem_map.cc" \
    "$work/art/libartbase/base/mem_map_unix.cc" \
    "$work/art/libartbase/base/logging.cc" \
    "$work/art/libartbase/base/unix_file/fd_file.cc" \
    "$work/libbase/logging.cpp" "$work/libbase/stringprintf.cpp" \
    "$work/libbase/strings.cpp" "$work/libbase/threads.cpp"; do
    object=${unit##*/}
    # __FILE__ entra nas mensagens de CHECK. Os prefixos fixos tornam o ELF reprodutível.
    "$ndk_bin/clang++" "$@" -O2 -fno-exceptions -fno-rtti -ffunction-sections \
        -fdata-sections -Wno-vla-cxx-extension -ffile-prefix-map="$work"=src \
        -ffile-prefix-map="$root"=aether -c "$unit" -o "$work/bitmap/$object.o" \
        2> "$work/bitmap/$object.log" || { cat "$work/bitmap/$object.log" >&2; exit 1; }
done
"$ndk_bin/clang++" --target="aarch64-linux-android$API_LEVEL" -static-libstdc++ \
    -unwindlib=none -Wl,-z,max-page-size=16384,--gc-sections \
    "$work"/bitmap/*.o -llog -o "$out/art-bitmap-probe"
bitmap_digest=$(shasum -a 256 "$out/art-bitmap-probe")
bitmap_digest=${bitmap_digest%% *}
test "$bitmap_digest" = 2be5176ffc95354e39ea94f64a4ecbd562a0e257d21a2ee2c293e98ec7e04351
"$ndk_bin/llvm-readelf" -hlWd "$out/art-bitmap-probe" > "$out/art-bitmap-probe.elf.txt"
awk '$1 == "LOAD" { n++; if ($NF != "0x4000" || / RWE /) bad=1 }
     END { exit(n && !bad ? 0 : 1) }' "$out/art-bitmap-probe.elf.txt"
"$ndk_bin/llvm-objdump" -d "$out/art-bitmap-probe" > "$work/bitmap.asm"
if grep -Eq '\b(svc|tpidr_el0|[xw]18)\b' "$work/bitmap.asm"; then
    echo 'o ELF do bitmap requer nova auditoria de ABI' >&2
    exit 1
fi

# O construtor patchado passa a base da arena e 4 GiB às duas criações.
"$ndk_bin/clang++" "$@" -O2 \
    -c "$work/art/runtime/gc/space/space.cc" -o "$work/space.o"
"$ndk_bin/llvm-objdump" -dr --demangle \
    "$work/space.o" > "$out/bitmap-constructor.asm"
"$ndk_bin/llvm-nm" -u "$work/space.o" > "$out/bitmap-constructor.imports"
grep -Fq gAetherHeapBase "$out/bitmap-constructor.imports"
awk '/>:$/ { inside = index($0, "DiscontinuousSpace::DiscontinuousSpace(") > 0 }
     inside && /R_AARCH64_.*art::gAetherHeapBase/ { base++ }
     inside && /mov[[:space:]]+x2, #0x100000000/ { span++ }
     END { exit(base >= 1 && span == 2 ? 0 : 1) }' "$out/bitmap-constructor.asm"

bitmap_expected=$(printf '%s\n' \
    'ART LOS bitmap: base alta, offsets reversíveis e 16384 palavras' \
    'ART LOS consumers: Set, Test, Walk, CopyFrom, Clear e limite de SweepWalk')
bitmap_guest=/data/local/tmp/aether-diff/art-bitmap-probe
"$adb" -s "$serial" push "$out/art-bitmap-probe" "$bitmap_guest"
"$adb" -s "$serial" shell "chmod 755 '$bitmap_guest' && timeout -k 2 15 '$bitmap_guest'" \
    > "$out/bitmap-android.stdout"
printf '%s\n' "$bitmap_expected" | cmp - "$out/bitmap-android.stdout"
"$driver" linux-launch art-bitmap > "$out/bitmap-macos.stdout" 2> "$out/bitmap-macos.stderr"
grep -Fxq "sha256: $bitmap_digest" "$out/bitmap-macos.stdout"
grep -Fxq 'linux: exit_group=0' "$out/bitmap-macos.stderr"
grep -Fx -e 'ART LOS bitmap: base alta, offsets reversíveis e 16384 palavras' \
    -e 'ART LOS consumers: Set, Test, Walk, CopyFrom, Clear e limite de SweepWalk' \
    "$out/bitmap-macos.stdout" | cmp - "$out/bitmap-android.stdout"
printf 'bitmap do LOS: mesmo ELF e status 0 nos dois ambientes: %s\n' "$bitmap_digest"
