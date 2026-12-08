#!/bin/sh
# Oracle for the five events consumed by IntentFirewall.RuleObserver.
set -eu
cd "$(dirname "$0")/../.."
tests/differential/reference.sh check
sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}
serial=$(tests/differential/reference.sh serial)
"$sdk/platform-tools/adb" -s "$serial" shell -T sh -s <<'ANDROID'
set -eu
work=$(mktemp -d /data/local/tmp/aether-ifw-events.XXXXXXXX)
watcher=
cleanup() {
    if [ -n "$watcher" ]; then kill "$watcher" 2>/dev/null || :; wait "$watcher" 2>/dev/null || :; fi
    rm -rf "$work"
}
trap cleanup EXIT
mkdir "$work/watched"
toybox inotifyd - "$work/watched:nwymd" > "$work/events" &
watcher=$!
# Wait for the real inotify watch to appear in the owned process.
for i in $(seq 1 100); do
    if grep -qs '^inotify wd:' /proc/"$watcher"/fdinfo/*; then break; fi
    sleep 0.05
done
grep -qs '^inotify wd:' /proc/"$watcher"/fdinfo/*
printf '<rules/>\n' > "$work/watched/a.xml"
mv "$work/watched/a.xml" "$work/in-transit"
mv "$work/in-transit" "$work/watched/b.xml"
rm "$work/watched/b.xml"
for i in $(seq 1 100); do
    if [ "$(wc -l < "$work/events")" -ge 5 ]; then break; fi
    sleep 0.05
done
awk '{print $1, $3}' "$work/events" > "$work/observed"
cat "$work/observed"
printf '%s\n' 'n a.xml' 'w a.xml' 'm a.xml' 'y b.xml' 'd b.xml' > "$work/expected"
cmp "$work/expected" "$work/observed"
ANDROID
