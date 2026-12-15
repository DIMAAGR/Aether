#!/bin/sh
set -eu
cd "$(dirname "$0")/../../.."
. tests/fixtures/java-toolchain.sh
out=target/differential/framework-probe/direct
work=$(mktemp -d "${TMPDIR:-/tmp}/aether-direct.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir -p "$out" "$out/client"
src=tests/fixtures/framework-probe
"$javac" --release 11 -cp "$android_jar" -d "$work" "$src/FrameworkProbe.java" \
    "$src/HeadlessServer.java" "$src/InstallActivityProbe.java"
"$d8" --debug --min-api 35 --lib "$android_jar" --output "$out" \
    "$work/FrameworkProbe.class" "$work/HeadlessServer.class"
"$d8" --min-api 35 --output "$out/client" "$work/InstallActivityProbe.class"
shasum -a 256 "$out/classes.dex" "$out/client/classes.dex"
