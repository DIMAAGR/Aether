#!/bin/bash
# Build the r1 ext4/SELinux host tools for macOS and prove they rebuild an
# upstream APEX payload filesystem.
#
# usage: run.sh RESOLVED_XML APEX FILE_CONTEXTS_NAME WORK
#   RESOLVED_XML        resolved.xml of the r1 checkout (pins every project)
#   APEX                APEX built on Linux by the r1 apexer (the reference)
#   FILE_CONTEXTS_NAME  system/sepolicy/apex/<name>-file_contexts of that APEX
#   WORK                work directory (sources, tools, inputs, result)
#
# Sources are cloned at the r1 tag and must resolve to the revision that
# RESOLVED_XML pins; any other revision stops the run. The two text inputs of
# apexer (the module's file_contexts and mke2fs.conf) are read from the pinned
# system/sepolicy and system/extras revisions.
set -euo pipefail
resolved=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
apex=$(cd "$(dirname "$2")" && pwd)/$(basename "$2")
fc_name=$3
work=$4
here=$(cd "$(dirname "$0")" && pwd)
debugfs=${DEBUGFS:-/opt/homebrew/opt/e2fsprogs/sbin/debugfs}
tag=android-15.0.0_r1
mkdir -p "$work/src" "$work/inputs"
work=$(cd "$work" && pwd)

pinned() {
  python3 -I - "$resolved" "$1" <<'EOF'
import sys, xml.etree.ElementTree as E
root = E.parse(sys.argv[1]).getroot()
for p in root.iter("project"):
    if p.get("path", p.get("name")) == sys.argv[2]:
        print(p.get("revision")); break
else:
    sys.exit(f"{sys.argv[2]} not in resolved.xml")
EOF
}

projects="bionic system/core system/libbase system/logging external/e2fsprogs external/selinux external/pcre
external/zlib external/avb external/fmtlib external/boringssl"
root=$(cd "$here/../../../.." && pwd)
for p in $projects; do
  want=$(pinned "$p")
  if [[ ! -d "$work/src/$p/.git" ]]; then
    if [[ $p == bionic ]]; then
      # The UAPI headers have names that differ only in case, so this sparse
      # checkout is never clean on a case-insensitive volume and stays a
      # direct clone. Only the revision is checked, as before.
      git clone -q --depth=1 --filter=blob:none --sparse --branch "$tag" "https://android.googlesource.com/platform/$p" "$work/src/$p"
      git -C "$work/src/$p" sparse-checkout set libc/kernel/uapi libc/kernel/android/uapi
    else
      # Verified clean checkout from the shared store, as an APFS clone.
      python3 -I "$root/tests/support/artifacts.py" checkout --branch "$tag" \
        --url "https://android.googlesource.com/platform/$p" --rev "$want" "$work/src/$p" > /dev/null
    fi
  fi
  have=$(git -C "$work/src/$p" rev-parse HEAD)
  [[ $have == "$want" ]] || { echo "revision mismatch $p: resolved=$want clone=$have" >&2; exit 1; }
  echo "source $p $have"
done

fetch() {  # fetch PROJECT PATH OUT at the pinned revision
  local rev; rev=$(pinned "$1")
  curl -fsSL "https://android.googlesource.com/platform/$1/+/$rev/$2?format=TEXT" | base64 -D > "$3"
  echo "input $1 $rev $2 $(shasum -a 256 "$3" | cut -d' ' -f1)"
}
fetch system/sepolicy "apex/$fc_name-file_contexts" "$work/inputs/$fc_name-file_contexts"
fetch system/extras ext4_utils/mke2fs.conf "$work/inputs/mke2fs.conf"

python3 -I "$here/build_host.py" "$work/src" "$work/out" --uapi linux/capability.h \
  sefcontext_compile e2fsdroid mke2fs resize2fs > "$work/build.log" 2>&1 || { tail -40 "$work/build.log"; exit 1; }
grep -E '^(e2fsdroid|mke2fs|resize2fs|sefcontext_compile) [0-9a-f]{64}$' "$work/build.log" || true

python3 -I "$here/payload_equivalence.py" "$work/out/bin" "$apex" "$work/inputs/$fc_name-file_contexts" \
  "$work/inputs/mke2fs.conf" "$work/src/external/avb/avbtool.py" "$debugfs" "$work/equivalence"
