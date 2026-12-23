#!/bin/bash
# Exercise the shipped installer on an isolated, disposable GitHub runner.
set -euo pipefail
[[ "${GITHUB_ACTIONS:-}" == true && "${RUNNER_ENVIRONMENT:-}" == github-hosted ]]
[[ ! -e /Applications/Aether && ! -L /Applications/Aether ]]
[[ "$(uname -m)" == arm64 ]]
image=$1
fixture=$2
expected=$(awk '$2=="counter.apk"{print $1}' tests/fixtures/visual-probes/signed.lock)
[[ -n "$expected" && "$(shasum -a 256 "$fixture" | cut -d' ' -f1)" == "$expected" ]]
work=$(mktemp -d "$RUNNER_TEMP/aether.noindex.XXXXXXXX")
mkdir "$work"/{home,empty,mount}
hdiutil attach -readonly -nobrowse -mountpoint "$work/mount" "$image"
trap 'hdiutil detach "$work/mount"' EXIT
packages=("$work/mount"/*.pkg)
[[ ${#packages[@]} == 1 ]]
cmp "${packages[0]}" "dist/${packages[0]##*/}"
sudo /usr/sbin/installer -pkg "${packages[0]}" -target /
cli='/Applications/Aether/Aether Installer.app/Contents/Helpers/aether'
cd "$work/empty"
clean=(env -i HOME="$work/home" TMPDIR="$work/home/" PATH=/usr/bin:/bin LANG=en_US.UTF-8)
"${clean[@]}" "$cli" inspect --signature "$fixture"
"${clean[@]}" "$cli" install --yes "$fixture"
for attempt in first reopen; do
    "${clean[@]}" AETHER_LAUNCHER_PACKAGE=dev.aether.probes.counter \
        "$cli" run dev.aether.probes.counter --hold 3 -l >"$work/$attempt.log" 2>&1 ||
        { tail -30 "$work/$attempt.log"; exit 1; }
    grep -Fxq AETHER_FIRST_FRAME "$work/$attempt.log"
done
if grep -rE --include='*.log' --include='*.stderr' --include='*.stdout' 'SIGABRT|FATAL EXCEPTION|JNI DETECTED ERROR|Fatal signal|panic(ked)? at|Exception in thread' \
    "$work"/*.log "$work/home/Library/Application Support/Aether/Sessions"; then
    exit 1
else
    test "$?" -eq 1
fi
