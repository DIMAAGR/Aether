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
            server) expected=064fa05b1465e1409bdbb3c2c2a36cfe82714e47119e04e82f17626460b40cb3 ;;
            client) expected=3dc0902a3fe48248c515a369645461987db9d8c4dd0cda63262fb0ba358860a5 ;;
        esac
        test "$(shasum -a 256 "$work/$file/classes.dex" | cut -d' ' -f1)" = "$expected"
    done
    mv "$work/worker/classes.dex" "$out/worker/classes.dex"
fi
mv "$work/server/classes.dex" "$out/classes.dex"
mv "$work/client/classes.dex" "$out/client/classes.dex"
shasum -a 256 "$out/classes.dex" "$out/client/classes.dex"
