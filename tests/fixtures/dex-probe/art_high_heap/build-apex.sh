#!/usr/bin/env bash
# Run in a dedicated, already synced AOSP android-15.0.0_r1 checkout.
set -eo pipefail

if [[ $# != 1 ]]; then
    echo "uso: $0 <checkout AOSP android-15.0.0_r1>" >&2
    exit 2
fi
if [[ $(uname -sm) != 'Linux x86_64' ]]; then
    echo 'a build Soong desta revisão precisa de um ambiente Linux x86_64' >&2
    exit 2
fi

patches=$(cd "$(dirname "$0")" && pwd)
cd "$1"
if [[ ! -f build/envsetup.sh || ! -d .repo/manifests || ! -d build/soong ]]; then
    echo 'checkout AOSP incompleto' >&2
    exit 2
fi
test "$(git -C .repo/manifests rev-parse HEAD)" = 2f91a1ccd8a14ab34358ef141bfb1fc68d200bb4
while read -r directory repository revision _; do
    case "$directory" in ''|\#*) continue ;; esac
    case "$directory" in
        art|bionic) path=$directory ;;
        *) path=$repository ;;
    esac
    if [[ $(git -C "$path" rev-parse HEAD) != "$revision" ||
          -n $(git -C "$path" status --porcelain) ]]; then
        echo "revisão ou árvore de trabalho divergente: $path" >&2
        exit 2
    fi
done < "$patches/sources.lock"

git -C art apply --check --whitespace=error-all "$patches"/000*.patch
git -C art apply --whitespace=error-all "$patches"/000*.patch

export ART_AETHER_HIGH_HEAP=true
export ART_USE_CXX_INTERPRETER=true
export ART_USE_READ_BARRIER=false
export ART_DEFAULT_GC_TYPE=SS
source build/envsetup.sh
lunch aosp_arm64-ap3a-userdebug
test "$(get_build_var TARGET_MAX_PAGE_SIZE_SUPPORTED)" = 16384
test "$(get_build_var TARGET_NO_BIONIC_PAGE_SIZE_MACRO)" = true
m com.android.art
product_out=$(get_build_var PRODUCT_OUT)
payload=$(find "$product_out/system/apex" -maxdepth 1 -type f \
    \( -name 'com.android.art.apex' -o -name 'com.android.art.capex' \) -print -quit)
if [[ -z "$payload" ]]; then
    echo 'não foi encontrada a APEX com.android.art no produto' >&2
    exit 1
fi
sha256sum "$payload"
