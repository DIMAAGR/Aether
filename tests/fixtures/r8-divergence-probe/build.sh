#!/bin/sh
# Builds the R8 divergence probe and stages the module dex it runs.
# Usage: build.sh COLAB_DIR
# COLAB_DIR holds the r8-before and r8-after trees exported by r8_libraries.py.
set -eu
cd "$(dirname "$0")/../../.."
colab=${1:?directory with the r8-before and r8-after exports}
sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}
tools="$sdk/build-tools/36.1.0"
out=target/differential/r8-divergence-probe
work=$(mktemp -d "${TMPDIR:-/tmp}/aether-r8-probe.XXXXXXXX")
trap 'rm -rf "$work"' EXIT

stage() {
    test "$(shasum -a 256 "$1" | cut -d ' ' -f 1)" = "$2" || {
        echo "erro: $1 fora da exportação fixada" >&2
        exit 1
    }
    cp "$1" "$out/$3"
}

mkdir -p "$out"
# The build variants are the dex jars the APEX received; the r1 variants come
# from the rerun in the original r1 library context.
stage "$colab/r8-before/service-permission/service-permission.jar" \
    60a63b126c3f2cb3f4663f348ac3dad8e6213b5d5b7cb5d59210bfe3ee05d830 permission-build.jar
stage "$colab/r8-after/service-permission/upstream/dex/classes.dex" \
    4646f24f7573159e48b3cc445dd71ef39daa6228ff490aad6895d85a104348bf permission-r1.dex
stage "$colab/r8-before/service-sdksandbox/service-sdksandbox.jar" \
    4c5fb8bf35b799789402fac2461f56bd7694bd47ff7068093133b8c4d2c3b45f sdksandbox-build.jar
stage "$colab/r8-after/service-sdksandbox/upstream/dex/classes.dex" \
    30e2f1092a94d87287ff8a68b359a49e518e33e7cd410ccf0f40a5485978aaca sdksandbox-r1.dex

fixture=tests/fixtures/r8-divergence-probe
mkdir "$work/declarations" "$work/classes" "$work/dex"
find "$fixture/compile-only" -name '*.java' | sort > "$work/declarations.txt"
javac --release 11 -cp "$sdk/platforms/android-35/android.jar" -d "$work/declarations" \
    @"$work/declarations.txt"
find "$fixture/src" -name '*.java' | sort > "$work/sources.txt"
javac --release 11 -cp "$sdk/platforms/android-35/android.jar:$work/declarations" \
    -d "$work/classes" @"$work/sources.txt"
# Only the probe's own classes enter the dex; the declarations resolve at run
# time to the module classes under test.
find "$work/classes" -name '*.class' | sort > "$work/classes.txt"
"$tools/d8" --debug --min-api 35 --lib "$sdk/platforms/android-35/android.jar" \
    --classpath "$work/declarations" --output "$work/dex" @"$work/classes.txt"
"$tools/dexdump" -d "$work/dex/classes.dex" > "$work/dump.txt"
if grep -q "Class descriptor  : 'L\(android\|com\)/" "$work/dump.txt"; then
    echo "erro: declarações de compilação entraram no dex" >&2
    exit 1
fi
for form in \
    'viaList:(Ljava/util/List;Ljava/lang/Object;)Z' \
    'viaSet:(Ljava/util/Set;Ljava/lang/Object;)Z' \
    'viaObject:(Ljava/lang/Object;Ljava/lang/Object;)Z'; do
    case $form in
        viaList*) expected='invoke-interface {[^}]*}, Ljava/util/List;.equals:' ;;
        viaSet*) expected='invoke-interface {[^}]*}, Ljava/util/Set;.equals:' ;;
        *) expected='invoke-virtual {[^}]*}, Ljava/lang/Object;.equals:' ;;
    esac
    awk -v method="RuntimeForms.$form" 'index($0, method) { found = 1; next }
        found && /\|\[/ { exit } found' "$work/dump.txt" | grep -q "$expected" || {
        echo "erro: forma de chamada inesperada em $form" >&2
        exit 1
    }
done
cp "$work/dex/classes.dex" "$out/classes.dex"
shasum -a 256 "$out"/classes.dex "$out"/permission-* "$out"/sdksandbox-*
