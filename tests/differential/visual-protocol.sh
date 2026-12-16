#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."
. tests/fixtures/java-toolchain.sh
work=$(mktemp -d "${TMPDIR:-/tmp}/aether-protocol.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
src=tests/fixtures/framework-probe
"$javac" --release 11 -cp "$android_jar" -d "$work" "$src/FrameworkProbe.java" \
    "$src/HeadlessServer.java" "$src/VisualInputProtocolTest.java"
"$java_home/bin/java" -cp "$work:$android_jar" VisualInputProtocolTest
