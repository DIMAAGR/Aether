#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
target="$root/target/traces-build"
mkdir -p "$target"
work=$(mktemp -d "$target/bundle.XXXXXXXX")
app="$work/Aether Traces.app"
mac="$app/Contents/MacOS"
res="$app/Contents/Resources"
mkdir -p "$mac" "$res" "$work/Traces.iconset"

CARGO_INCREMENTAL=0 cargo build --release --locked --offline -j 2 \
    --manifest-path "$here/../admin/Cargo.toml" --target-dir "$target" --bin aether-traces-reader
cp "$target/release/aether-traces-reader" "$mac/"
xcrun swiftc -swift-version 5 -target arm64-apple-macos14.0 -parse-as-library -O \
    "$here"/Sources/*.swift -o "$mac/aether-traces"
xcrun swift "$here/bundle/Icon.swift" "$work/Traces.iconset"
iconutil -c icns "$work/Traces.iconset" -o "$res/Traces.icns"

version=$(awk -F'"' '/^version = /{print $2;exit}' "$root/Cargo.toml")
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+\+[0-9]+$ ]]
sed -e "s/VERSION_NUMBER/${version%%+*}/" -e "s/BUILD_NUMBER/${version#*+}/" \
    "$here/bundle/Info.plist" > "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist"
printf '%s\n' "$root" > "$res/Workspace.txt"
codesign --force --sign - "$mac/aether-traces-reader"
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"
printf '%s\n' "$app"
