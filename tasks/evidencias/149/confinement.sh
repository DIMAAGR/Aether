#!/bin/sh
# AET-149: one JSON line per visual session and per artd generation with the
# confinement cost the worker reported, or null when it ran without a profile.
# usage: confinement.sh <activity-dir>...
status=0
for d in "$@"; do
  f="$d/activity-probe.stderr"
  [ -f "$f" ] || continue
  ms=$(sed -n 's/^confinement: applied in \([0-9.]*\) ms$/\1/p' "$f" | head -1)
  first=$(sed -n 's/^first_frame_ms=//p' "$d/preview.stdout" 2>/dev/null | head -1)
  printf '{"session":"%s","confinement_ms":%s,"first_frame_ms":%s}\n' "$(basename "$d")" "${ms:-null}" "${first:-null}"
  [ -n "$ms" ] || status=1
done
for d in "$@"; do
  for f in "$d"/artd-*.stderr; do
    [ -f "$f" ] || continue
    ms=$(sed -n 's/^confinement: applied in \([0-9.]*\) ms$/\1/p' "$f" | head -1)
    printf '{"session":"%s","worker":"%s","confinement_ms":%s}\n' "$(basename "$d")" "$(basename "$f" .stderr)" "${ms:-null}"
    [ -n "$ms" ] || status=1
  done
done
exit $status
