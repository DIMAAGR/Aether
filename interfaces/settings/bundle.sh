#!/bin/bash
# Builds "Aether Settings.app" under target/settings.noindex, signed ad hoc for
# this Mac and bound to the release CLI of the same checkout. Installs nothing.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
target=${CARGO_TARGET_DIR:-$root/target}
target=$(mkdir -p "$target" && cd "$target" && pwd)
cli="$target/release/aether"
[ -x "$cli" ] || { echo "build the CLI first: cargo build --release --locked --features keystore" >&2; exit 1; }
cargo build --release --locked --manifest-path "$here/Cargo.toml" --target-dir "$target" "$@"

full=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)
out="$target/settings.noindex"
app="$out/Aether Settings.app"
work="$out/new"
rm -rf "$work"
mkdir -p "$work/Contents/MacOS" "$work/Contents/Resources" "$work/icon.iconset"
cp "$target/release/aether-settings" "$work/Contents/MacOS/"
cp "$root/LICENSE" "$root/NOTICE" "$root/THIRD_PARTY_NOTICES.md" "$work/Contents/Resources/"
for side in 16 32 128 256 512; do
    sips -z $side $side "$root/assets/brand/aether-mark.png" --out "$work/icon.iconset/icon_${side}x${side}.png" >/dev/null
    sips -z $((side * 2)) $((side * 2)) "$root/assets/brand/aether-mark.png" --out "$work/icon.iconset/icon_${side}x${side}@2x.png" >/dev/null
done
iconutil -c icns "$work/icon.iconset" -o "$work/Contents/Resources/icon.icns"
rm -r "$work/icon.iconset"
cp "$here/bundle/Info.plist" "$work/Contents/Info.plist"
plutil -replace CFBundleShortVersionString -string "${full%%+*}" "$work/Contents/Info.plist"
plutil -replace CFBundleVersion -string "${full#*+}" "$work/Contents/Info.plist"
plutil -replace AetherCLI -string "$cli" "$work/Contents/Info.plist"
# The installed Android apps run the command of the main checkout.
if [ "$(git -C "$root" rev-parse --path-format=absolute --git-dir)" != "$(git -C "$root" rev-parse --path-format=absolute --git-common-dir)" ]; then
    plutil -insert AetherSeparateBuild -bool true "$work/Contents/Info.plist"
fi
plutil -lint -s "$work/Contents/Info.plist"
codesign --force --sign - --options runtime --identifier dev.aether.settings "$work"
codesign --verify --strict "$work"
rm -rf "$app"
mv "$work" "$app"
echo "$app"
