#!/bin/sh
# AET-149 build 42: negative controls of the scripted battery. Each run must
# fail, and for its own reason: a malformed script never starts, and an
# OCR expectation or a pixel digest the app never shows times out. Usage: script_controls.sh <aether>
cd "$(dirname "$0")/../../.." || exit 2
AETHER=${1:?usage: script_controls.sh <aether>}
HERE=tasks/evidencias/118
status=0
for case in malformed:script\ failure=malformed unmatched:script\ failure=timeout\ step=2 mismatch:script\ failure=timeout\ step=2; do
  name=${case%%:*}; reason=${case#*:}
  out=$(mktemp) || exit 2
  env AETHER_APP_SCRIPT="$PWD/$HERE/calculator-$name.script" "$AETHER" run org.fossify.math -l --hold 120 > "$out" 2>&1
  rc=$?
  dir=$(sed -n 's/.*evidência \([^ ]*\).*/\1/p' "$out" | tail -1)
  cat "$out"; rm -f "$out"
  if [ "$rc" -eq 0 ] || [ -z "$dir" ] || ! grep -qx "$reason" "$dir/preview.stdout"; then
    echo "control $name: rc=$rc unexpected"; status=1
  else
    echo "control $name: refused rc=$rc ($reason)"
  fi
done
exit $status
