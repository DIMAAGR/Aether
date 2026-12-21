#!/bin/sh
set -eu
mac=src/platforms/macos
scratch=$(mktemp -d "${TMPDIR:-/tmp}/dock-check.XXXXXXXX")
trap 'rm -rf "$scratch"' EXIT
cat "$mac/android_window.swift" tasks/evidencias/079/dock_window.swift > "$scratch/window.swift"
xcrun swiftc -warnings-as-errors -parse-as-library -D AETHER_WINDOW_CHECKS -D AETHER_HOSTED_PRESENTATION \
    -import-objc-header "$mac/frame_reader.h" "$scratch/window.swift" "$mac/dock_loading.swift" -o "$scratch/check"
AETHER_DOCK_CONTROL=1 "$scratch/check" -1 1 Dock 0
