#!/bin/sh
# Sign a locally built probe (isolation by default, or media) with its own
# local authority, as the four lab fixtures were: EC P-384, v1 signer
# VISUAL-P, v3 and v4. `init` creates the authority once under the Git
# directory; signing never creates or rotates it.
# The signed APK is pinned by digest in signed.lock and by signer in
# verified.lock. ECDSA is randomized, so re-signing changes the digest.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../.." && pwd)
sdk=${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}
tools="$sdk/build-tools/36.1.0"
auth="$(git -C "$root" rev-parse --absolute-git-dir)/aether-visual-isolation-authority-v1"
if [ "${1:-}" = init ]; then
    test ! -e "$auth"
    staged=$(mktemp -d "$(dirname "$auth")/authority.XXXXXXXX")
    chmod 700 "$staged"
    openssl rand -base64 48 > "$staged/password"
    keytool -genkeypair -keystore "$staged/fixture.p12" -storetype PKCS12 \
        -storepass:file "$staged/password" -alias visual-probe -keyalg EC -groupname secp384r1 \
        -validity 3650 -dname "CN=Aether Visual Isolation Test" >/dev/null 2>&1
    mv "$staged" "$auth"
    exit 0
fi
label=${1:-isolation}
case "$label" in isolation | media) ;; *) echo "usage: sign.sh [init | isolation | media]" >&2; exit 2 ;; esac
test -f "$auth/fixture.p12"
out="$root/target/differential/visual-probes/ref-m05-close4"
mkdir -p "$out"
work=$(mktemp -d "${TMPDIR:-/tmp}/aether-sign.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
"$tools/apksigner" sign --ks "$auth/fixture.p12" --ks-pass "file:$auth/password" \
    --ks-key-alias visual-probe --v1-signer-name VISUAL-P --v1-signing-enabled true \
    --v2-signing-enabled false --v3-signing-enabled true --v4-signing-enabled true \
    --min-sdk-version 35 --out "$work/$label.apk" "$here/build/$label-unsigned.apk" 2>/dev/null
test ! -e "$out/$label.apk"
mv "$work/$label.apk.idsig" "$out/$label.apk.idsig"
mv "$work/$label.apk" "$out/$label.apk"
shasum -a 256 "$out/$label.apk"
