#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."
sh tests/fixtures/graphics-buffer/build-mapper.sh
tests/differential/reference.sh check
serial=$(tests/differential/reference.sh serial)
device() { "${ANDROID_HOME:-$HOME/Library/Android/sdk}/platform-tools/adb" -s "$serial" "$@"; }
guest=/data/local/tmp/aether-mapper
device shell mkdir -p "$guest"
for name in probe mapper.aether.so; do
    source=target/differential/graphics-mapper/$name
    device push "$source" "$guest/$name"
    digest=$(shasum -a 256 "$source" | cut -d' ' -f1)
    test "$(device shell sha256sum "$guest/$name")" = "$digest  $guest/$name"
done
device shell "$guest/probe" "$guest/mapper.aether.so" > target/differential/graphics-mapper/android.stdout
out=target/differential/graphics-mapper
sh tests/differential/graphics-mapper-host.sh --built > "$out/host.stdout" 2> "$out/host.stderr" || {
    cat "$out/host.stderr" >&2
    exit 1
}
grep '^mapper v5 ' "$out/host.stdout" > "$out/host.result"
cmp "$out/android.stdout" "$out/host.result"
cat "$out/host.result"
