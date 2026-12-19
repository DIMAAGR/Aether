#!/bin/sh
# AET-170: os XML de etc/compatconfig gerados pelo build da referência
# (platform_compat_config). Eles não existem nas fontes r1, então saem da
# imagem fixada em reference.lock, sem extrair a partição: o debugfs lê o
# ext4 de system no lugar. Cada arquivo confere com o lock da sessão e entra
# no armazém imutável, de onde system_profile.rs o publica.
#
#   tests/fixtures/aosp-profile/compat_config.sh
set -eu
cd "$(dirname "$0")/../../.."
sdk=${ANDROID_HOME:-"$HOME/Library/Android/sdk"}
image=$sdk/system-images/android-35/google_apis_ps16k/arm64-v8a/system.img
debugfs=${AETHER_DEBUGFS:-/opt/homebrew/opt/e2fsprogs/sbin/debugfs}
lock=src/core/app/activity/compat_config.lock

test "$(shasum -a 256 "$image" | cut -d ' ' -f1)" = \
    "$(sed -n 's/^sha256_system.img=//p' tests/differential/reference.lock)" ||
    { echo "digest divergente: $image" >&2; exit 1; }
work=$(mktemp -d /private/tmp/aet170-XXXXXX)
trap 'rm -rf "${work:?}"' EXIT
# Layout fixado pelo digest (ver audit/run.sh): o ext4 de system começa no
# bloco 768 de 4 KiB.
while read -r guest digest; do
    name=${guest##*/}
    "$debugfs" -R "dump /$guest $work/$name" "$image?offset=3145728" >/dev/null 2>&1
    python3 -I tests/support/artifacts.py put "$work/$name" --expect "$digest" >/dev/null
    echo "$digest $guest"
done < "$lock"
test "$("$debugfs" -R "ls /system/etc/compatconfig" "$image?offset=3145728" 2>/dev/null |
    tr -s ' ' '\n' | grep -c '\.xml$')" = "$(wc -l < "$lock" | tr -d ' ')" ||
    { echo "a imagem tem XML fora do lock" >&2; exit 1; }
