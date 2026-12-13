#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."
. tests/fixtures/java-toolchain.sh
tests/differential/reference.sh check
serial=$(tests/differential/reference.sh serial)
device() { "${ANDROID_HOME:-$HOME/Library/Android/sdk}/platform-tools/adb" -s "$serial" "$@"; }
for service in media.audio_policy media.audio_flinger audio; do
    result=$(device shell service check "$service")
    echo "$result"
    test "$result" = "Service $service: found"
done
for lib in libaudioclient.so libandroid_runtime.so; do
    path=/system/lib64/$lib
    digest=$(awk -v path="$path" '$1=="file" && $2==path {print $3}' tests/differential/window-manager-files.lock)
    test "$(device shell sha256sum "$path")" = "$digest  $path"
done
stage=$(mktemp -d "${TMPDIR:-/tmp}/aether-audio.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
"$javac" --release 11 -cp "$android_jar" -d "$stage" tests/fixtures/system-server/AudioPolicyProbe.java
"$d8" --min-api 35 --output "$stage" "$stage/AudioPolicyProbe.class"
remote=$(device shell mktemp -d /data/local/tmp/aether-audio.XXXXXXXX)
case "$remote" in /data/local/tmp/aether-audio.????????) ;; *) exit 1 ;; esac
trap 'rm -rf "$stage"; device shell rm -f "$remote/classes.dex"; device shell rmdir "$remote"' EXIT
device push "$stage/classes.dex" "$remote/classes.dex"
test "$(shasum -a 256 "$stage/classes.dex" | cut -d" " -f1)" = "$(device shell sha256sum "$remote/classes.dex" | cut -d" " -f1)"
device shell "chmod 400 $remote/classes.dex && CLASSPATH=$remote/classes.dex app_process /system/bin AudioPolicyProbe"
