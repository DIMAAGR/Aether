#!/bin/sh
# Run against the authorized AET-004 AVD. Requires its serial to be available.
set -eu
cd "$(dirname "$0")/../.."
. tests/fixtures/ndk.sh
dir=$(mktemp -d target/differential/verity-digest.XXXXXXXX)
serial=$(tests/differential/reference.sh serial)
adb=$sdk_root/platform-tools/adb
curl -fsSL 'https://android.googlesource.com/platform/external/fsverity-utils/+/android-15.0.0_r1/include/libfsverity.h?format=TEXT' -o "$dir/header.b64"
base64 -D -i "$dir/header.b64" -o "$dir/libfsverity.h"
"$adb" -s "$serial" pull /system/lib64/libfsverity.so "$dir/libfsverity.so" >&2
(cd "$dir" && shasum -a 256 -c - >&2) <<'HASH'
52b2ea79eab3d2e5a98790cd1efb9623a9068cbd59376858efac78151986b05f  libfsverity.h
e060bb5a162e769f25eb1564dc984e57f2107e1f1fd374773c41df1b5559d0a4  libfsverity.so
HASH
"$ndk_bin/clang" --target=aarch64-linux-android35 -O2 -Wall -Wextra -Werror \
    -Wl,-z,max-page-size=16384 -I"$dir" tests/fixtures/system-server/verity_digest.c \
    "$dir/libfsverity.so" -Wl,--allow-shlib-undefined -o "$dir/digest"
remote=$("$adb" -s "$serial" shell 'mktemp -d /data/local/tmp/aether-verity.XXXXXXXX' | tr -d '\r')
case "$remote" in /data/local/tmp/aether-verity.????????) ;; *) exit 1;; esac
trap '"$adb" -s "$serial" shell rm -rf "$remote"' EXIT
"$adb" -s "$serial" push "$dir/digest" "$remote/probe" >&2
"$adb" -s "$serial" shell "$remote/probe" | tr -d '\r' > "$dir/observed"
cat "$dir/observed"
diff -u tests/fixtures/system-server/verity-digests.android15 "$dir/observed"
