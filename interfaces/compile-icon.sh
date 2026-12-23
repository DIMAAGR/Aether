#!/bin/bash
# Install the icon of an app in the staging bundle before signing: the layered
# catalog with Xcode 26 or later, or the same drawing as a plain ICNS.
set -euo pipefail
source_icon=$1
contents=$2
plist="$contents/Info.plist"
name=$(basename "$source_icon" .icon)
resources="$contents/Resources"
icns="$resources/${3:-icon.icns}"
if ! xcrun --find actool >/dev/null 2>&1 ||
   ! xcodebuild -version 2>/dev/null | awk '/^Xcode /{ok=($2+0>=26)} END{exit !ok}'; then
    echo "Xcode 26+ unavailable. Drawing a plain ICNS for $name." >&2
    exec xcrun swift "$(dirname "$0")/draw-icon.swift" "$source_icon" "$icns"
fi
[ ! -e "$resources/Assets.car" ] || { echo "An asset catalog already exists. Compile the assets together." >&2; exit 1; }
minimum=$(plutil -extract LSMinimumSystemVersion raw -o - "$plist")
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
xcrun --sdk macosx actool "$source_icon" --compile "$scratch" \
    --platform macosx --target-device mac --app-icon "$name" \
    --minimum-deployment-target "$minimum" \
    --output-partial-info-plist "$scratch/partial.plist"
test -s "$scratch/Assets.car"
cp "$scratch/Assets.car" "$resources/Assets.car"
if [ -s "$scratch/$name.icns" ]; then
    cp "$scratch/$name.icns" "$icns"
fi
plutil -replace CFBundleIconName -string "$name" "$plist"
