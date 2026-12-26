#!/bin/sh
# Build and sign the animated scenes into the folder given. It is the counter
# fixture with other Dart code, so its build and its locks of inputs are reused.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
out=${1:?usage: build.sh OUTPUT_DIR}
mkdir -p "$out"
work=$(mktemp -d "${TMPDIR:-/tmp}/aether-scenes.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/tests/fixtures"
ln -s "$here/../../../essentials" "$work/essentials"
cp -R "$here/../flutter-counter" "$work/tests/fixtures/scenes"
cp "$here/lib/main.dart" "$work/tests/fixtures/scenes/lib/main.dart"
rm "$work/tests/fixtures/scenes/sha256.lock"
if [ -f "$here/sha256.lock" ]; then cp "$here/sha256.lock" "$work/tests/fixtures/scenes/"; fi
sed -i '' -e 's/package="org.example.fluttercounter"/package="org.example.flutterscenes"/' \
    -e 's/"\.MainActivity"/"org.example.fluttercounter.MainActivity"/' -e 's/Flutter Counter/Flutter Scenes/' \
    "$work/tests/fixtures/scenes/AndroidManifest.xml"
sh "$work/tests/fixtures/scenes/build.sh" "$work/out"
mv "$work/out/flutter-counter.apk" "$out/flutter-scenes.apk"
