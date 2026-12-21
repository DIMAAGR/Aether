#!/bin/bash
set -eu
args=()
for f in *.apk; do if [[ ! -e "$f.calls" ]];then args+=("$f");fi;done
if (( ${#args[@]} )); then bash "$AUD/scan.sh" "${args[@]}"; fi
left=()
for f in *.apk.calls; do if [[ ! -e proof/${f%%.*}.json.gz ]]; then left+=("${f%%.*}");fi;done
if (( ${#left[@]} )); then python3 "$AUD/summarize.py" "${left[@]}"; fi
