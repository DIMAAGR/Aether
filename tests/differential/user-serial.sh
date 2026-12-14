#!/bin/sh
# Compare the Android inode contract with the scoped Darwin volume test.
set -eu
cd "$(dirname "$0")/../.."
. tests/fixtures/ndk.sh
tests/differential/reference.sh check
serial=$(tests/differential/reference.sh serial)
adb="$sdk_root/platform-tools/adb"
mkdir -p target/differential/aet-030
probe=target/differential/aet-030/user-serial
"$ndk_bin/clang" --target=aarch64-linux-android35 -O2 -fPIE -pie -Wall -Wextra -Werror \
    -Wl,-z,now,-z,max-page-size=16384,--build-id=sha1 \
    tests/fixtures/system-server/user_serial.c -o "$probe"
shasum -a 256 "$probe"
remote="/data/local/tmp/aether-serial-$(uuidgen)"
trap '"$adb" -s "$serial" shell rm -f "$remote"' EXIT
"$adb" -s "$serial" push "$probe" "$remote"
digest=$("$adb" -s "$serial" shell sha256sum "$remote")
test "${digest%% *}" = "$(shasum -a 256 "$probe" | cut -d' ' -f1)"
"$adb" -s "$serial" shell chmod 700 "$remote"
reference=$("$adb" -s "$serial" shell "$remote")
printf '%s\n' "$reference"
host=$(cargo test --locked --lib user_serial_is_create_only_persistent_and_scoped_to_volume -- --nocapture)
printf '%s\n' "$host"
expected=$(printf '%s\n' "$reference" | grep '^user[.]serial ')
actual=$(printf '%s\n' "$host" | grep '^user[.]serial ')
test "$expected" = "$actual"
