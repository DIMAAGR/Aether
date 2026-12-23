#!/bin/bash
# AET-184: a checkout-bound runtime cannot be distributed as a standalone app.
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
binary=${1:-"$root/target/release/aether"}
test -x "$binary"
if LC_ALL=C grep -aF "$root" "$binary" >/dev/null; then
    echo "the CLI depends on the build checkout" >&2
    exit 1
else
    test "$?" -eq 1
fi
