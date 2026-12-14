#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."
. tests/fixtures/java-toolchain.sh
tests/differential/reference.sh check
serial=$(tests/differential/reference.sh serial)
device() { "${ANDROID_HOME:-$HOME/Library/Android/sdk}/platform-tools/adb" -s "$serial" "$@"; }
stage=$(mktemp -d "${TMPDIR:-/tmp}/aether-keystore.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
"$javac" --release 11 -cp "$android_jar" -d "$stage" tests/fixtures/system-server/KeystoreImportProbe.java
"$d8" --min-api 35 --output "$stage" "$stage/KeystoreImportProbe.class"
remote=$(device shell mktemp -d /data/local/tmp/aether-keystore.XXXXXXXX)
case "$remote" in /data/local/tmp/aether-keystore.????????) ;; *) exit 1 ;; esac
trap 'rm -rf "$stage"; device shell rm -f "$remote/classes.dex"; device shell rmdir "$remote"' EXIT
device push "$stage/classes.dex" "$remote/classes.dex"
test "$(shasum -a 256 "$stage/classes.dex" | cut -d" " -f1)" = "$(device shell sha256sum "$remote/classes.dex" | cut -d" " -f1)"
device shell "chmod 400 $remote/classes.dex && CLASSPATH=$remote/classes.dex app_process /system/bin KeystoreImportProbe"
