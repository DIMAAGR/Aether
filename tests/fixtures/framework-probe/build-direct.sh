#!/bin/sh
set -eu
cd "$(dirname "$0")/../../.."
. tests/fixtures/java-toolchain.sh
case ${1:-direct} in
    direct) out=target/differential/framework-probe/direct ;;
    visual) out=target/differential/framework-probe/visual-v2 ;;
    *) exit 2 ;;
esac
work=$(mktemp -d "${TMPDIR:-/tmp}/aether-direct.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir -p "$out" "$out/client" "$work/server" "$work/client"
src=tests/fixtures/framework-probe
"$javac" --release 11 -cp "$android_jar" -d "$work" "$src/FrameworkProbe.java" \
    "$src/HeadlessServer.java" "$src/InstallActivityProbe.java"
"$d8" --debug --min-api 35 --lib "$android_jar" --output "$work/server" \
    "$work/FrameworkProbe.class" "$work/HeadlessServer.class"
"$d8" --min-api 35 --output "$work/client" "$work/InstallActivityProbe.class"
if [ "${1:-direct}" = visual ]; then
    mkdir -p "$work/worker" "$out/worker"
    "$javac" --release 11 -cp "$android_jar" -d "$work/worker" "$src/visual/FrameworkProbe.java"
    "$d8" --debug --min-api 35 --lib "$android_jar" --output "$work/worker" "$work/worker/FrameworkProbe.class"
    for file in server client worker; do
        case $file in
            worker) expected=0c42c6bb80e10f131977675d38646f12a2c458458d7faf01a11be1f9af64f240 ;;
            server) expected=c83291809c8b33a39dc7e331ab501abdd9efd9a048932cf1f828090d0e31ce24 ;;
            client) expected=9c0cfcf6ac736a097e678008a931e1162f04f2bb25dbc68c4e007a7b948d7ec9 ;;
        esac
        test "$(shasum -a 256 "$work/$file/classes.dex" | cut -d' ' -f1)" = "$expected"
    done
    mv "$work/worker/classes.dex" "$out/worker/classes.dex"
fi
mv "$work/server/classes.dex" "$out/classes.dex"
mv "$work/client/classes.dex" "$out/client/classes.dex"
shasum -a 256 "$out/classes.dex" "$out/client/classes.dex"
