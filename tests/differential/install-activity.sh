#!/bin/sh
# Invoked by activity-probe.sh. The caller owns package installation and cleanup.
set -eu
cd "$(dirname "$0")/../.."
out=${1:?expected fixture directory}
. tests/fixtures/java-toolchain.sh
tests/differential/reference.sh check
serial=$(tests/differential/reference.sh serial)
device() { "$sdk/platform-tools/adb" -s "$serial" "$@"; }
apk=$out/activity-probe.apk
digest=$(shasum -a 256 "$apk" | cut -d' ' -f1)
test "$(test -f "$apk" && "$sdk/build-tools/36.1.0/aapt2" dump packagename "$apk")" = dev.aether.activityprobe
if device shell pm path dev.aether.activityprobe | grep -q '^package:'; then
    echo 'Activity Probe already installed' >&2
    exit 1
fi
"$javac" --release 11 -cp "$android_jar" -d "$out" tests/fixtures/framework-probe/InstallActivityProbe.java
"$d8" --min-api 35 --output "$out" "$out/InstallActivityProbe.class"
remote=$(device shell mktemp -d /data/local/tmp/aether-install.XXXXXXXX)
case "$remote" in /data/local/tmp/aether-install.????????) ;; *) exit 1 ;; esac
trap 'device shell "rm -f $remote/classes.dex $remote/activity-probe.apk && rmdir $remote"' EXIT
device push "$out/classes.dex" "$apk" "$remote/"
device shell "chmod 400 $remote/classes.dex $remote/activity-probe.apk"
test "$(shasum -a 256 "$out/classes.dex" | cut -d' ' -f1)" = "$(device shell sha256sum "$remote/classes.dex" | cut -d' ' -f1)"
invoke() {
    device shell "CLASSPATH=$remote/classes.dex app_process /system/bin InstallActivityProbe $remote/activity-probe.apk $1"
}
if invoke 0000000000000000000000000000000000000000000000000000000000000000 > "$out/invalid-hash.log" 2>&1; then
    echo 'unexpected acceptance of wrong digest' >&2
    exit 1
fi
grep -F 'SecurityException: APK hash mismatch' "$out/invalid-hash.log"
invoke "$digest"
