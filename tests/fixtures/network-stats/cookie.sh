#!/bin/sh
set -eu
cd "$(dirname "$0")/../../.."
. tests/fixtures/ndk.sh
tests/differential/reference.sh check
serial=$(tests/differential/reference.sh serial)
device() { "$sdk_root/platform-tools/adb" -s "$serial" "$@"; }
out=target/differential/network-stats
mkdir -p "$out"
"$ndk_bin/aarch64-linux-android35-clang" -O2 -Wall -Werror tests/fixtures/network-stats/cookie.c -landroid -o "$out/cookie"
remote=$(device shell mktemp -d /data/local/tmp/aether-cookie.XXXXXXXX)
case "$remote" in /data/local/tmp/aether-cookie.????????) ;; *) exit 1 ;; esac
trap 'device shell rm -f "$remote/cookie"; device shell rmdir "$remote"' EXIT
device push "$out/cookie" "$remote/cookie"
test "$(shasum -a 256 "$out/cookie" | cut -d" " -f1)" = "$(device shell sha256sum "$remote/cookie" | cut -d" " -f1)"
device shell "chmod 500 $remote/cookie && $remote/cookie"
