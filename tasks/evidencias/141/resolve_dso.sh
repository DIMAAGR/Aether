#!/bin/sh
# Resolve only public platform paths from the compiled image catalog.
set -eu
hash=$(jq -ser 'map(.idle)|unique|if length==1 then .[0] else error("different DSO") end' "$1")
awk '$NF ~ /\.so$/ {print $NF}' src/subsystems/linux/arch/aarch64_darwin/art-images.tsv | sort -u |
while IFS= read -r guest; do
    line=$(printf %s "$guest" | shasum -a 256)
    if test "${line%% *}" = "$hash"; then printf '%s\n' "$guest"; fi
done | awk '{print} END {if (NR!=1) exit 1}'
