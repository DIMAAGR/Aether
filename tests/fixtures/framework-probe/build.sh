#!/bin/sh
set -eu
cd "$(dirname "$0")/../../.."
. tests/fixtures/java-toolchain.sh
out=target/differential/framework-probe
classes=$(mktemp -d "${TMPDIR:-/tmp}/aether-framework.XXXXXXXX")
trap 'rm -rf "$classes"' EXIT
mkdir -p "$out"
"$javac" --release 11 -cp "$android_jar" -d "$classes" \
    tests/fixtures/framework-probe/FrameworkProbe.java \
    tests/fixtures/framework-probe/HistoricalAppProbe.java
"$d8" --debug --min-api 35 \
    --output "$out" "$classes/FrameworkProbe.class"
shasum -a 256 "$out/classes.dex"
mkdir -p "$out/app-specialization"
"$d8" --debug --min-api 35 --lib "$android_jar" --classpath "$classes" \
    --output "$out/app-specialization" "$classes/HistoricalAppProbe.class"
test "$(shasum -a 256 "$out/app-specialization/classes.dex" | cut -d' ' -f1)" = 5643b9f102c6aedfd2185120b877c21b43b34f23e084c70ff1a0d816435f9f56
shasum -a 256 "$out/app-specialization/classes.dex"
