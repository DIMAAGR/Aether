#!/bin/sh
set -eu
cd "$(dirname "$0")/../../.."
if [ "$#" -ne 2 ] || [ "$1" != --serial ] || [ -z "$2" ]; then
    echo "uso: $0 --serial SERIAL" >&2
    exit 2
fi
serial=$2
. tests/fixtures/ndk.sh
adb="$sdk_root/platform-tools/adb"
snapshot=target/differential/art/high-heap-apex/files/apex/com.android.art
runner=target/differential/art/upstream/dalvikvm64
dex=target/differential/art/reference/references.dex
printf '%s  %s\n'     77b129f6262e42d0ff567f81fd32cb1bb9ce8971058d8a15f3bfbb6e27ed83ba     "$snapshot/lib64/libart.so" | shasum -a 256 -c -
remote=$("$adb" -s "$serial" shell mktemp -d /data/local/tests/unrestricted/aether-0004.XXXXXXXX)
case "$remote" in /data/local/tests/unrestricted/aether-0004.*) ;; *) exit 1 ;; esac
trap '"$adb" -s "$serial" shell rm -rf -- "$remote"' EXIT
"$adb" -s "$serial" shell "mkdir -p '$remote/bin' '$remote/art-root/etc'"
"$adb" -s "$serial" push "$runner" "$remote/bin/dalvikvm64"
"$adb" -s "$serial" push "$snapshot/lib64" "$remote/"
"$adb" -s "$serial" push "$snapshot/javalib" "$remote/"
"$adb" -s "$serial" push "$dex" "$remote/references.dex"
"$adb" -s "$serial" push tests/fixtures/dex-probe/public.libraries.txt "$remote/art-root/etc/public.libraries.txt"
for pair in "bin/dalvikvm64:$runner" "lib64/libart.so:$snapshot/lib64/libart.so" "references.dex:$dex"; do
    remote_file=${pair%%:*}
    path=${pair#*:}
    expected=$(shasum -a 256 "$path")
    observed=$("$adb" -s "$serial" shell "sha256sum '$remote/$remote_file'")
    test "${expected%% *}" = "${observed%% *}"
    printf '%s\n' "$observed"
done
bcp="$remote/javalib/core-oj.jar:$remote/javalib/core-libart.jar:$remote/javalib/okhttp.jar:$remote/javalib/bouncycastle.jar:$remote/javalib/apache-xml.jar:/apex/com.android.i18n/javalib/core-icu4j.jar"
"$adb" -s "$serial" shell "chmod 700 '$remote/bin/dalvikvm64' && ANDROID_ROOT='$remote/art-root' LD_LIBRARY_PATH='$remote/lib64:/apex/com.android.i18n/lib64' timeout -k 2 30 '$remote/bin/dalvikvm64' -Xgc:SS -Xint -Xusejit:false -Xnoimage-dex2oat '-Ximage:$remote/no-boot.art' '-Xbootclasspath:$bcp' -Xms16m -Xmx256m -Xuse-stderr-logger -verbose:gc,image,heap -cp '$remote/references.dex' HighHeapDexProbe"
