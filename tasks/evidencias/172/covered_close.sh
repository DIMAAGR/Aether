#!/bin/sh
# Needs an unlocked graphical session. Exit 3 means the desktop blocked it.
set -eu
mac=src/platforms/macos
scratch=$(mktemp -d "${TMPDIR:-/tmp}/covered-check.XXXXXXXX")
trap 'rm -rf "$scratch"' EXIT
cat "$mac/android_window.swift" tasks/evidencias/172/covered_close.swift > "$scratch/window.swift"
xcrun swiftc -warnings-as-errors -parse-as-library -D AETHER_WINDOW_CHECKS -D AETHER_HOSTED_PRESENTATION \
    -import-objc-header "$mac/frame_reader.h" "$scratch/window.swift" "$mac/dock_loading.swift" -o "$scratch/check"
"$scratch/check"
