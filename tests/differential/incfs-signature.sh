#!/bin/sh
# Compare Android's IncFS path and signature results on owned and system archives.
set -eu
cd "$(dirname "$0")/../.."
apk=${1:?signed Aether Activity Probe APK}
apex=${2:?ART 0004 APEX from the hosted profile}
printf '%s  %s\n' d07ebc3194d25ab0a88a5b10d5c595dfc1e36120c1c7808baf3e5e59dce7733d "$apex" | shasum -a 256 -c
. tests/fixtures/ndk.sh
work=$(mktemp -d target/differential/incfs-signature.XXXXXXXX)
adb=$sdk_root/platform-tools/adb
serial=$(tests/differential/reference.sh serial)
curl -fsSL --max-time 30 'https://android.googlesource.com/platform/system/incremental_delivery/+/android-15.0.0_r1/incfs/include/incfs_ndk.h?format=TEXT' -o "$work/header.b64"
base64 -D -i "$work/header.b64" -o "$work/incfs_ndk.h"
"$adb" -s "$serial" pull /system/lib64/libincfs.so "$work/libincfs.so" >&2
(cd "$work" && shasum -a 256 -c -) <<'HASH'
82856bd1cb1dcc07d9e20c8d4f7923da26ba327d2626f41d7f6cbf1a812c0a7a  incfs_ndk.h
4d38aad1fc3a99015467b639a3eabf8e2d9c705f6fd59583b4b6ab38c0163d19  libincfs.so
HASH
"$ndk_bin/clang" --target=aarch64-linux-android35 -O2 -Wall -Wextra -Werror \
    -I"$work" tests/fixtures/system-server/incfs_signature.c "$work/libincfs.so" \
    -Wl,--allow-shlib-undefined,-z,max-page-size=16384 -o "$work/probe"
remote=$("$adb" -s "$serial" shell 'mktemp -d /data/local/tmp/aether-incfs.XXXXXXXX' | tr -d '\r')
case "$remote" in /data/local/tmp/aether-incfs.????????) ;; *) exit 1;; esac
trap '"$adb" -s "$serial" shell rm -rf "$remote"' EXIT
"$adb" -s "$serial" push "$work/probe" "$remote/probe" >&2
"$adb" -s "$serial" push "$apk" "$remote/activity-probe.apk" >&2
"$adb" -s "$serial" push "$apex" "$remote/com.android.art.apex" >&2
for archive in "$remote/com.android.art.apex" "$remote/activity-probe.apk" /system/framework/framework-res.apk; do
    "$adb" -s "$serial" shell "$remote/probe" "$archive"
done
