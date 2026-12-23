#!/bin/sh
set -eu
# The installer ships this binary, and it accepts macOS 14.
export MACOSX_DEPLOYMENT_TARGET=14.0
cd "$(dirname "$0")/../../.."
work=essentials/android/uapi/source
selinux="$work/selinux"
policy="$work/policy/precompiled_sepolicy"
contexts="$work/policy/plat_service_contexts"

test "$(git -C "$selinux" rev-parse HEAD)" = 8d5c7f06d074449dbb3dad7fcb531ec02ff0c0d1
test -z "$(git -C "$selinux" status --porcelain --untracked-files=no)"
test "$(shasum -a 256 "$policy" | awk '{ print $1 }')" = 8bfa04effc08f18b3140826af9aef8c6d1ed642e6e9f803d290297ea7cafbf67
test "$(shasum -a 256 "$contexts" | awk '{ print $1 }')" = 59ed05aad51dc3d792f032532f9f1ab6e3e6cd652ad4f9f54d33d40795d45fc3
activity=$(awk '$1 == "activity" { print $2 }' "$contexts")
test -n "$activity"
make -C "$selinux/libsepol/src" -j 3 DISABLE_CIL=y CFLAGS=-O2 libsepol.a
cc -std=c11 -Wall -Wextra -Werror -I"$selinux/libsepol/include" \
    tests/fixtures/binder-uapi/policy.c "$selinux/libsepol/src/libsepol.a" -o "$work/check-policy"
"$work/check-policy" "$policy" "$activity"
