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
    "$src/HeadlessServer.java" "$src/InstallActivityProbe.java" "$src/HistoricalAppProbe.java"
"$d8" --debug --min-api 35 --lib "$android_jar" --output "$work/server" \
    "$work/FrameworkProbe.class" "$work/HeadlessServer.class"
"$d8" --min-api 35 --output "$work/client" "$work/InstallActivityProbe.class"
mkdir -p "$work/app-specialization" target/differential/framework-probe/app-specialization
"$d8" --debug --min-api 35 --lib "$android_jar" --classpath "$work" \
    --output "$work/app-specialization" "$work/HistoricalAppProbe.class"
test "$(shasum -a 256 "$work/app-specialization/classes.dex" | cut -d' ' -f1)" = 5643b9f102c6aedfd2185120b877c21b43b34f23e084c70ff1a0d816435f9f56
if [ "${1:-direct}" = visual ]; then
    mkdir -p "$work/worker" "$out/worker"
    "$javac" --release 11 -cp "$android_jar" -d "$work/worker" "$src/visual/FrameworkProbe.java"
    "$d8" --debug --min-api 35 --lib "$android_jar" --output "$work/worker" "$work/worker/FrameworkProbe.class"
    for file in server client worker; do
        case $file in
            worker) expected=01af4a4de6d50219b0c0d234a9a98edb392439bd8e0a18ba0ee3fa5dcd6640b0 ;;
            server) expected=885eabbd20b3933baaf1fdfcce19761334ee6ea330cfdf305e33b3e283930e68 ;;
            client) expected=9c0cfcf6ac736a097e678008a931e1162f04f2bb25dbc68c4e007a7b948d7ec9 ;;
        esac
        test "$(shasum -a 256 "$work/$file/classes.dex" | cut -d' ' -f1)" = "$expected"
    done
    mv "$work/worker/classes.dex" "$out/worker/classes.dex"
fi
mv "$work/server/classes.dex" "$out/classes.dex"
mv "$work/client/classes.dex" "$out/client/classes.dex"
mv "$work/app-specialization/classes.dex" target/differential/framework-probe/app-specialization/classes.dex
shasum -a 256 "$out/classes.dex" "$out/client/classes.dex"
shasum -a 256 target/differential/framework-probe/app-specialization/classes.dex
