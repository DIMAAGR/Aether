#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."
. tests/fixtures/java-toolchain.sh
tests/differential/reference.sh check
serial=$(tests/differential/reference.sh serial)
device() { "${ANDROID_HOME:-$HOME/Library/Android/sdk}/platform-tools/adb" -s "$serial" "$@"; }
jar=/apex/com.android.tethering/javalib/service-connectivity.jar
apk=$(device shell pm path com.google.android.connectivity.resources)
apk=${apk#package:}
case "$apk" in /apex/com.android.tethering/priv-app/*/ServiceConnectivityResourcesGoogle.apk) ;; *) exit 1;; esac
test "$(device shell sha256sum "$jar")" = "8b3c8273f3ee72fec006e1a6c1bc84336930a47cc282dd1fe281f98fa535283f  $jar"
test "$(device shell sha256sum "$apk")" = "7a3f666083df6b9ea45db99ab5f03cdc92c11c9e6aa00f984dcfe6943e416e4c  $apk"
archive=$(python3 -I tests/fixtures/aosp-profile/connectivity.py)
stage=$(mktemp -d "${TMPDIR:-/tmp}/aether-res.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
"$javac" --release 11 -cp "$android_jar" -d "$stage" tests/fixtures/aosp-profile/ConnectivityProbe.java
"$d8" --min-api 35 --output "$stage" "$stage/ConnectivityProbe.class"
remote=$(device shell mktemp -d /data/local/tmp/aether-res.XXXXXXXX)
case "$remote" in /data/local/tmp/aether-res.????????) ;; *) exit 1 ;; esac
trap 'rm -rf "$stage"; device shell rm -f "$remote/classes.dex" "$remote/resources.apk"; device shell rmdir "$remote"' EXIT
device push "$stage/classes.dex" "$remote/classes.dex"
device push "$archive" "$remote/resources.apk"
for file in classes.dex resources.apk; do
    local_file="$stage/$file"
    if [ "$file" = resources.apk ]; then local_file=$archive; fi
    test "$(shasum -a 256 "$local_file" | cut -d" " -f1)" = "$(device shell sha256sum "$remote/$file" | cut -d" " -f1)"
done
device shell "chmod 400 $remote/* && CLASSPATH=$remote/classes.dex app_process /system/bin ConnectivityProbe $jar $apk $remote/resources.apk"
