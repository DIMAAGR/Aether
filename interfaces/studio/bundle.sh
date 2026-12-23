#!/bin/bash
# Builds "Aether Studio.app" under target/studio, signed ad hoc for this Mac.
# Developer ID, notarization and an installer belong to AET-167.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
target=${CARGO_TARGET_DIR:-$root/target}
app="$target/studio/Aether Studio.app"
cargo build --release --locked --manifest-path "$here/Cargo.toml" --target-dir "$target" "$@"

full=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)
version=${full%%+*}
build=${full#*+}
work="$target/studio/new"
rm -rf "$work"
mkdir -p "$work/Contents/MacOS" "$work/Contents/Resources"
cp "$target/release/aether-studio" "$work/Contents/MacOS/"
cp "$here/bundle/icon.icns" "$work/Contents/Resources/"
cp "$root/LICENSE" "$root/NOTICE" "$root/THIRD_PARTY_NOTICES.md" "$work/Contents/Resources/"
for f in "$here"/assets/fonts/*.txt "$here"/assets/icons/LICENSE*; do
    [ -f "$f" ] && cp "$f" "$work/Contents/Resources/$(basename "$(dirname "$f")")-$(basename "$f")"
done
sed -e "s/@VERSION@/$version/" -e "s/@BUILD@/$build/" "$here/bundle/Info.plist" > "$work/Contents/Info.plist"
bash "$root/interfaces/compile-icon.sh" "$root/assets/icons/AetherStudio.icon" "$work/Contents"
plutil -lint -s "$work/Contents/Info.plist"
codesign --force --sign - --options runtime --identifier dev.aether.studio "$work"
codesign --verify --strict "$work"
rm -rf "$app"
mv "$work" "$app"
echo "$app"
