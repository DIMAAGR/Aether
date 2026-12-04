#!/bin/sh
# Confere o APK de teste: hash registrado e biblioteca idêntica ao Native Probe.
# Uso: ./verify.sh
set -eu

EXPECTED_SHA256="f919a1b7e6ec7fbe6dbcf73ba92749a355613a14263fae2433eac27bf14b6154"

here=$(cd "$(dirname "$0")" && pwd)
apk="$here/build/probe.apk"
probe="$here/../native-probe/build/libprobe.so"

actual=$(shasum -a 256 "$apk" | cut -d' ' -f1)
[ "$actual" = "$EXPECTED_SHA256" ] || {
    echo "FALHA SHA-256 do APK: $actual" >&2
    exit 1
}
echo "ok    SHA-256 do APK igual ao registrado"

packaged=$(unzip -p "$apk" lib/arm64-v8a/libprobe.so | shasum -a 256 | cut -d' ' -f1)
reference=$(shasum -a 256 "$probe" | cut -d' ' -f1)
[ "$packaged" = "$reference" ] || {
    echo "FALHA libprobe.so do APK difere do Native Probe" >&2
    exit 1
}
echo "ok    lib/arm64-v8a/libprobe.so idêntica a native-probe/build/libprobe.so"
echo "sha256 $actual  probe.apk"
