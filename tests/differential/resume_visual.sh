#!/bin/sh
# A single bounded pass after the host display becomes available.
set -eu
cd "$(dirname "$0")/../.."
mkdir -p target/differential
gate=$(mktemp -d target/differential/display-gate.XXXXXXXX)
trap 'rm -f "$gate/await_display"; rmdir "$gate"' EXIT
xcrun swiftc -warnings-as-errors tests/fixtures/graphics-buffer/await_display.swift -o "$gate/await_display"
"$gate/await_display" "$@"
if [ "${1-}" = "--check" ]; then exit 0; fi
status=0
cohort() {
    "$gate/await_display" --check || return 2
    caffeinate -i python3 -u tests/differential/visual_cohort.py "$@" || status=1
}
cohort m06-hello-ba0a56b8ac m06-counter-ba0a56b8ac m06-input-230977eed0 m06-layout-5a03477127
cohort --pair m06-counter-ba0a56b8ac m06-counter-06653d3d0f
cohort --pair m06-counter-ba0a56b8ac m06-layout-5a03477127
exit "$status"
