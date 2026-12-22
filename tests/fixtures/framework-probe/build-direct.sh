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
    mkdir -p "$work/worker"
    "$javac" --release 11 -cp "$android_jar" -d "$work/worker" "$src/visual/FrameworkProbe.java"
    "$d8" --debug --min-api 35 --lib "$android_jar" --output "$work/worker" "$work/worker/FrameworkProbe.class"
    for file in server client worker; do
        case $file in
            worker) expected=a95a61b9ba24f631e3894c3c4fbb5d6f1b9e4e98aa0b2a11d51de72f8758295d ;;
            server) expected=885eabbd20b3933baaf1fdfcce19761334ee6ea330cfdf305e33b3e283930e68 ;;
            client) expected=9c0cfcf6ac736a097e678008a931e1162f04f2bb25dbc68c4e007a7b948d7ec9 ;;
        esac
        test "$(shasum -a 256 "$work/$file/classes.dex" | cut -d' ' -f1)" = "$expected"
    done
    # Installed builds pin the earlier worker by path and digest.
    zone=target/differential/framework-probe/visual-worker-v4
    mkdir -p "$zone"
    mv "$work/worker/classes.dex" "$zone/classes.dex"
fi
mv "$work/server/classes.dex" "$out/classes.dex"
mv "$work/client/classes.dex" "$out/client/classes.dex"
mv "$work/app-specialization/classes.dex" target/differential/framework-probe/app-specialization/classes.dex
shasum -a 256 "$out/classes.dex" "$out/client/classes.dex"
shasum -a 256 target/differential/framework-probe/app-specialization/classes.dex
