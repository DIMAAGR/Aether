#!/bin/sh
# Publica somente os recursos da prova e executa o Bionic de referência.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../../.." && pwd)
reference="$repo/tests/differential/reference.sh"
adb="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}/platform-tools/adb"
remote=/data/local/tmp/aether-diff/m03-namespace
local_root="$repo/target/differential/namespace/files"

case "$#:${1:-}" in
    0:) ;;
    1:--fallback-trace) ;;
    *) echo "uso: $0 [--fallback-trace]" >&2; exit 2 ;;
esac

"$reference" check
serial=$("$reference" serial)
"$here/build.sh"
"$here/verify.sh"
"$repo/tests/differential/runner/build.sh" >/dev/null
"$adb" -s "$serial" shell "mkdir -p '$remote/left' '$remote/right'"
"$adb" -s "$serial" push "$repo/tests/differential/runner/build/aether-ref" "$remote/ref" >/dev/null
"$adb" -s "$serial" shell "chmod 755 '$remote/ref'"

while read -r hash filename; do
    "$adb" -s "$serial" push "$here/build/$filename" "$remote/$filename" >/dev/null
    observed=$("$adb" -s "$serial" shell -n "sha256sum '$remote/$filename'" | awk '{print $1}')
    [ "$observed" = "$hash" ] || { echo "SHA-256 divergente: $filename" >&2; exit 1; }
done < "$here/sha256.lock"

mkdir -p "$local_root"
manifest=$(mktemp "$local_root/manifest.XXXXXX")
trap 'rm -f "$manifest"' EXIT HUP INT TERM
while read -r kind guest_path; do
    local_path="$local_root${guest_path}"
    if [ "$kind" = dir ]; then
        "$adb" -s "$serial" shell -n "test -d '$guest_path'"
        mkdir -p "$local_path"
        printf 'dir %s\n' "$guest_path" >> "$manifest"
        continue
    fi
    filename=${guest_path#"$remote"/}
    sha=$(awk -v name="$filename" '$2==name { print $1 }' "$here/sha256.lock")
    [ -n "$sha" ]
    cp "$here/build/$filename" "$local_path"
    stat=$("$adb" -s "$serial" shell -n "'$remote/ref' fs-info '$guest_path'")
    if [ "${#stat}" != 240 ] || ! printf '%s\n' "$stat" | grep -Eq '^[a-f0-9]+$'; then
        echo "statfs inválido: $guest_path" >&2
        exit 1
    fi
    printf 'file %s %s\nfs %s %s\n' "$guest_path" "$sha" "$guest_path" "$stat" >> "$manifest"
done < "$here/resources.txt"
mv "$manifest" "$local_root/manifest.txt"

"$adb" -s "$serial" shell "chmod 755 '$remote/linker-namespace'"
status=0
if [ "${1:-}" = --fallback-trace ]; then
    # Diagnóstico separado da execução normal. Força erro no primeiro socket
    # para observar a queda real do linker para stderr.
    "$adb" -s "$serial" shell "cd '$remote' && strace -f -e trace=socket,writev,exit_group -e inject=socket:error=EAFNOSUPPORT:when=1 -o fallback.trace ./linker-namespace" || status=$?
    "$adb" -s "$serial" pull "$remote/fallback.trace" "$local_root/../fallback.trace" >/dev/null
else
    "$adb" -s "$serial" shell "cd '$remote' && strace -f -o normal.trace ./linker-namespace" || status=$?
    "$adb" -s "$serial" pull "$remote/normal.trace" "$local_root/../normal.trace" >/dev/null
fi
printf 'Android namespace: exit_group(%s)\n' "$status"
[ "$status" = 42 ]
