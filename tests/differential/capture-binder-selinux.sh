#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."
tests/differential/reference.sh check
serial=$(tests/differential/reference.sh serial)
out=target/differential/aet-029/uapi/selinux-projection
mkdir -p "$out"
paths="
/sys/fs/selinux/enforce
/sys/fs/selinux/deny_unknown
/sys/fs/selinux/mls
/sys/fs/selinux/class/service_manager/index
/sys/fs/selinux/class/service_manager/perms/add
/sys/fs/selinux/class/service_manager/perms/find
/sys/fs/selinux/class/service_manager/perms/list
/system/etc/selinux/plat_service_contexts
/system_ext/etc/selinux/system_ext_service_contexts
"
for path in $paths; do
    mkdir -p "$(dirname "$out$path")"
    adb -s "$serial" exec-out cat "$path" > "$out$path"
    observed=$(shasum -a 256 "$out$path" | awk '{print $1}')
    reference=$(adb -s "$serial" shell -T "sha256sum $path" | awk '{print $1}')
    test "$observed" = "$reference"
    printf '%s  %s\n' "$observed" "$path"
done
adb -s "$serial" shell -T '/data/local/tmp/aether-diff/aether-ref fs-info /sys/fs/selinux' > "$out/statfs.hex"
test "$(wc -c < "$out/statfs.hex")" -eq 241
