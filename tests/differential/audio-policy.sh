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
case ${1:-} in
    ""|no-output) ;;
    *) exit 2 ;;
esac
device shell "chmod 400 $remote/classes.dex && CLASSPATH=$remote/classes.dex app_process /system/bin AudioPolicyProbe ${1:-}" > "$stage/result"
cat "$stage/result"
if [ "${1:-}" = no-output ]; then
    pid=$(sed -n 's/^negative pid=//p' "$stage/result")
    case "$pid" in ""|*[!0-9]*) exit 1 ;; esac
    grep '^no output ' "$stage/result" | LC_ALL=C sort > "$stage/observed"
    diff -u tests/differential/audio-none.expected "$stage/observed"
    device logcat -d --pid="$pid" -v raw 'AudioSystem-JNI:E' '*:S' > "$stage/jni"
    cat "$stage/jni"
    test "$(grep -cx 'Command failed for android_media_AudioSystem_setStreamVolumeIndex: -22' "$stage/jni")" = 12
    test "$(grep -cx 'Command failed for android_media_AudioSystem_setVolumeIndexForAttributes: -22' "$stage/jni")" = 15
fi
