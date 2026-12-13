#!/bin/sh
set -eu
cd "$(dirname "$0")/../../.."
. tests/fixtures/java-toolchain.sh
tests/differential/reference.sh check
serial=$(tests/differential/reference.sh serial)
adb="${ANDROID_HOME:-$HOME/Library/Android/sdk}/platform-tools/adb"
stage=$(mktemp -d "${TMPDIR:-/tmp}/aether-traffic.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
"$javac" --release 11 -cp "$android_jar" -d "$stage" tests/fixtures/network-stats/TrafficProbe.java
"$d8" --min-api 35 --output "$stage" "$stage/TrafficProbe.class"
remote=$("$adb" -s "$serial" shell mktemp -d /data/local/tmp/aether-traffic.XXXXXXXX)
case "$remote" in /data/local/tmp/aether-traffic.????????) ;; *) exit 1 ;; esac
trap 'rm -rf "$stage"; "$adb" -s "$serial" shell rm -f "$remote/classes.dex"; "$adb" -s "$serial" shell rmdir "$remote"' EXIT
"$adb" -s "$serial" push "$stage/classes.dex" "$remote/classes.dex"
test "$(shasum -a 256 "$stage/classes.dex" | cut -d" " -f1)" = "$("$adb" -s "$serial" shell sha256sum "$remote/classes.dex" | cut -d" " -f1)"
"$adb" -s "$serial" shell "chmod 400 $remote/classes.dex && CLASSPATH=$remote/classes.dex app_process /system/bin TrafficProbe"
