#!/bin/bash
set -eu
libs="$SDK/cmdline-tools/latest/lib/external/com"
cp=".:$(find "$libs/android/tools/smali" "$libs/google/guava" -name '*.jar' |paste -sd: -)"
javac -cp "$cp" -d . "$AUD/Calls.java"
java -Xmx380m -XX:ActiveProcessorCount=2 -cp "$cp" Calls "$@"
