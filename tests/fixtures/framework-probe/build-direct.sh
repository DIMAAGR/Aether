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
            worker) expected=482880d648ae14ffde53b00dcca166dd400c301b3ddba281014b4efd871986cc ;;
            server) expected=8cc8a4df3d18f06339cc8af50923f6871957f8013f126878afbce3e1f4c95306 ;;
            client) expected=ebe3b093033d6d6bfc0d6d1d2b88125aa7238a3d11727f22b56ad8830be11ff2 ;;
        esac
        test "$(shasum -a 256 "$work/$file/classes.dex" | cut -d' ' -f1)" = "$expected"
    done
    mv "$work/worker/classes.dex" "$out/worker/classes.dex"
fi
mv "$work/server/classes.dex" "$out/classes.dex"
mv "$work/client/classes.dex" "$out/client/classes.dex"
shasum -a 256 "$out/classes.dex" "$out/client/classes.dex"
