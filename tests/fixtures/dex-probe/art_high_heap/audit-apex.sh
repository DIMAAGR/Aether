#!/usr/bin/env bash
set -euo pipefail
export LC_ALL=C

cd "$1"
state=$2
drive=$3
apex=out/dist/com.android.art.apex
host=out/host/linux-x86
llvm=prebuilts/clang/host/linux-x86/clang-r522817/bin
test -s "$apex"
test -s "$state/manifest.resolved.xml"
test -x "$host/bin/deapexer"

work=$(mktemp -d "$state/apex-audit-XXXXXX")
mkdir "$work/report"
report=$work/report
ANDROID_HOST_OUT="$PWD/$host" "$host/bin/deapexer" extract "$apex" "$work/payload"
test -f "$work/payload/lib64/libart.so"
"$llvm/llvm-strings" "$work/payload/lib64/libart.so" |
    grep -Fx 'High heap requires the image-free C++ interpreter profile' > "$report/profile.txt"
cp "$state/"{sync,graph,build}*.log "$report/"
cp "$state/inputs.sha256" "$report/"

(
    cd "$work/payload"
    find . -type f -print0 | sort -z | xargs -0 -r sha256sum > "$report/payload.sha256"
    find . -type l -printf '%p -> %l\n' | sort > "$report/symlinks.txt"
)
bad=0
while IFS= read -r -d '' binary; do
    [[ $(od -An -tx1 -N4 "$binary" | tr -d ' \n') == 7f454c46 ]] || continue
    path=${binary#"$work/payload/"}
    target=$report/elf/$path
    mkdir -p "$(dirname "$target")"
    "$llvm/llvm-readelf" -hlWdVr -n -S --dyn-syms "$binary" > "$target.txt"
    if grep -q 'Machine:.*AArch64' "$target.txt"; then
        if awk '$1 == "LOAD" {
            flags = ""; for (i = 7; i < NF; i++) flags = flags $i
            if (flags ~ /W/ && flags ~ /E/) wx = 1
        } END { exit !wx }' "$target.txt"; then
            printf '%s: writable and executable PT_LOAD\n' "$path" >> "$report/elf-errors.txt"
            bad=1
        fi
        mapfile -t segments < <(awk '$1 == "LOAD" { print $2, $3, $NF }' "$target.txt")
        if (( ${#segments[@]} == 0 )); then
            printf '%s: missing PT_LOAD\n' "$path" >> "$report/elf-errors.txt"
            bad=1
        fi
        for segment in "${segments[@]}"; do
            read -r offset address alignment <<< "$segment"
            hex=^0x[0-9a-fA-F]+$
            if [[ ! $offset =~ $hex || ! $address =~ $hex || ! $alignment =~ $hex ]] ||
               (( alignment < 16384 || (offset & 16383) != (address & 16383) )); then
                printf '%s: incompatible 16 KiB PT_LOAD (%s)\n' "$path" "$segment" >> "$report/elf-errors.txt"
                bad=1
            fi
        done
        "$llvm/llvm-objdump" -d "$binary" | awk '
            /^[[:space:]]*[[:xdigit:]]+:/ && tolower($0) ~ /(^|[^[:alnum:]_])([xw]18|svc|tpidr_el0|tpidrro_el0)([^[:alnum:]_]|$)/ { print }
        ' > "$target.arm64-sites.txt"
    fi
done < <(find "$work/payload" -type f -print0 | sort -z)
grep -q 'Class:.*ELF64' "$report/elf/lib64/libart.so.txt"
grep -q 'Machine:.*AArch64' "$report/elf/lib64/libart.so.txt"

if (( bad )); then
    cat "$report/elf-errors.txt" >&2
    printf 'Audit evidence: %s\n' "$report" >&2
    exit 1
fi
destination=$(mktemp -d "$drive/artifacts-$(date -u +%Y%m%dT%H%M%SZ)-XXXXXX")
cp "$apex" "$state/manifest.resolved.xml" "$state/selection.xml" "$destination/"
tar -C "$report" -czf "$destination/elf-audit.tar.gz" .
(cd "$destination" && sha256sum com.android.art.apex manifest.resolved.xml selection.xml elf-audit.tar.gz > sha256.txt)
printf 'Artifacts: %s\n' "$destination"
