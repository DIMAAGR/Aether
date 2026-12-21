#!/bin/sh
# AET-170: os XML de etc/compatconfig gerados pelo build da referência
# (platform_compat_config). Eles não existem nas fontes r1, então saem da
# imagem fixada em reference.lock, sem extrair a partição: o debugfs lê o
# ext4 de system no lugar. Cada arquivo confere com o lock da sessão e entra
# no armazém imutável, de onde system_profile.rs o publica. As linhas
# apex/com.android.art/ vêm do payload ext4 do APEX do ART da mesma imagem
# (capex → original_apex → apex_payload.img), que o CompatConfig r1 lê em
# /apex/com.android.art/etc/compatconfig (passo 1b).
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
art=/system/apex/com.google.android.art.capex
"$debugfs" -R "dump $art $work/art.capex" "$image?offset=3145728" >/dev/null 2>&1
unzip -q -p "$work/art.capex" original_apex > "$work/art.apex"
unzip -q -p "$work/art.apex" apex_payload.img > "$work/art.img"
while read -r guest digest; do
    name=${guest##*/}
    case $guest in
    system/etc/compatconfig/*)
        "$debugfs" -R "dump /$guest $work/$name" "$image?offset=3145728" >/dev/null 2>&1 ;;
    apex/com.android.art/etc/compatconfig/*)
        "$debugfs" -R "dump /${guest#apex/com.android.art/} $work/$name" "$work/art.img" >/dev/null 2>&1 ;;
    *) echo "linha fora do formato: $guest" >&2; exit 1 ;;
    esac
    python3 -I tests/support/artifacts.py put "$work/$name" --expect "$digest" >/dev/null
    echo "$digest $guest"
done < "$lock"
count() { "$debugfs" -R "ls $1" "$2" 2>/dev/null | tr -s ' ' '\n' | grep -c '\.xml$'; }
test "$(count /system/etc/compatconfig "$image?offset=3145728")" = "$(grep -c '^system/' "$lock")" &&
    test "$(count /etc/compatconfig "$work/art.img")" = "$(grep -c '^apex/com.android.art/' "$lock")" ||
    { echo "a imagem tem XML fora do lock" >&2; exit 1; }
