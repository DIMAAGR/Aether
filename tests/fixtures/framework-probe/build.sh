#!/bin/sh
set -eu
cd "$(dirname "$0")/../../.."
. tests/fixtures/java-toolchain.sh
out=target/differential/framework-probe
classes=$(mktemp -d "${TMPDIR:-/tmp}/aether-framework.XXXXXXXX")
trap 'rm -rf "$classes"' EXIT
mkdir -p "$out"
"$javac" --release 11 -cp "$android_jar" -d "$classes" \
    tests/fixtures/framework-probe/FrameworkProbe.java
"$d8" --debug --min-api 35 \
    --output "$out" "$classes/FrameworkProbe.class"
shasum -a 256 "$out/classes.dex"
