#!/bin/sh
# Download the libraries of deps.lock (5.3 MB, Google Maven and Maven Central) into essentials.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
out="$here/../../../essentials/flutter/maven"
mkdir -p "$out"
while read -r sum url; do
    file="$out/${url##*/}"
    [ -f "$file" ] || curl -fsS --proto =https -o "$file" "$url"
    echo "$sum  $file" | shasum -a 256 -c - >/dev/null
done < "$here/deps.lock"
