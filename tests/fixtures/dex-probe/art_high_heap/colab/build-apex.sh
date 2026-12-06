#!/usr/bin/env bash
# Run in a dedicated, already synced Android 15 r1 checkout.
# AETHER_PROFILE escolhe a composição (export ou mainline). AETHER_JOBS,
# AETHER_HIGHMEM_JOBS e AETHER_GO_PROCS só mudam o paralelismo. Sem eles,
# valem os valores conservadores da receita original: 2, 1 e 2.
set -eo pipefail

case "$#:${2:-platform}" in
    1:platform|2:mainline-graph|2:mainline-apex) mode=${2:-platform} ;;
    *) echo "uso: $0 <checkout r1> [mainline-graph|mainline-apex]" >&2; exit 2 ;;
esac
if [[ $(uname -sm) != 'Linux x86_64' ]]; then
    echo 'a build Soong desta revisão precisa de um ambiente Linux x86_64' >&2
    exit 2
fi

colab=$(cd "$(dirname "$0")" && pwd)
patches=${colab%/*}
profile=${AETHER_PROFILE:-export}
jobs=${AETHER_JOBS:-2}
highmem_jobs=${AETHER_HIGHMEM_JOBS:-1}
go_procs=${AETHER_GO_PROCS:-2}
for value in "$jobs" "$highmem_jobs" "$go_procs"; do
    if [[ ! $value =~ ^[1-9][0-9]{0,3}$ ]]; then
        echo "paralelismo inválido: $value" >&2
        exit 2
    fi
done
if (( highmem_jobs > jobs )); then
    echo 'AETHER_HIGHMEM_JOBS não pode exceder AETHER_JOBS' >&2
    exit 2
fi
[[ $profile =~ ^[a-z][a-z0-9_]*$ && -f $colab/profiles/$profile.env ]] || {
    echo "perfil desconhecido: $profile" >&2
    exit 2
}
# shellcheck source=build.env
source "$colab/build.env"
# shellcheck disable=SC1090
source "$colab/profiles/$profile.env"

cd "$1"
if [[ ! -f build/envsetup.sh || ! -d .repo/manifests || ! -d build/soong ]]; then
    echo 'checkout AOSP incompleto' >&2
    exit 2
fi
if [[ $mode == platform ]]; then
    test "$(git -C .repo/manifests rev-parse HEAD)" = 2f91a1ccd8a14ab34358ef141bfb1fc68d200bb4
else
    cmp .repo/manifests/default.xml ../state/selection.xml
    if [[ $runtime == prebuilt ]]; then
        if [[ -e bionic/Android.bp || -e packages/modules/RuntimeI18n/apex/Android.bp ]]; then
            echo 'checkout misto de runtime; execute sync com a receita Mainline atual' >&2
            exit 2
        fi
        test "$(git -C prebuilts/runtime rev-parse HEAD)" = "$runtime_revision"
        test -z "$(git -C prebuilts/runtime status --porcelain)"
    fi
fi
test "$(git -C libcore rev-parse HEAD)" = a996d969fdd17c6707b84544e5d1c35e0c25b5cb
test -z "$(git -C libcore status --porcelain)"
while read -r directory repository revision _; do
    case "$directory" in ''|\#*) continue ;; esac
    # Bionic's source pin still applies to platform builds and the component
    # probe. The unbundled ART graph takes the runtime SDK from its snapshot.
    if [[ $runtime == prebuilt && $mode != platform && $directory == bionic ]]; then continue; fi
    case "$directory" in
        art|bionic) path=$directory ;;
        *) path=$repository ;;
    esac
    if [[ $(git -C "$path" rev-parse HEAD) != "$revision" ]] ||
       [[ $directory != art && -n $(git -C "$path" status --porcelain) ]]; then
        echo "revisão ou árvore de trabalho divergente: $path" >&2
        exit 2
    fi
done < "$patches/sources.lock"

# Compute the tree of each prefix from the original commit, independently of
# the current index. Resume applies the rest of the series to a clean tree,
# to a restored checkpoint with a prefix of the series or to a completely
# applied series.
patch_series=("$patches"/000[0-9]-*.patch)
patch_check=$(mktemp -d)
trap 'rm -f "$patch_check/index"; rmdir "$patch_check"' EXIT
prefix_trees=()
expected_tree=$(
    export GIT_INDEX_FILE="$patch_check/index"
    git -C art read-tree HEAD
    git -C art write-tree
    for patch in "${patch_series[@]}"; do
        git -C art apply --cached --whitespace=error-all "$patch"
        git -C art write-tree
    done
)
while IFS= read -r prefix_tree; do prefix_trees+=("$prefix_tree"); done <<< "$expected_tree"
expected_tree=${prefix_trees[${#prefix_trees[@]} - 1]}
if [[ -z $(git -C art ls-files --others --exclude-standard) ]] && git -C art diff --quiet; then
    current_tree=$(git -C art write-tree)
    for applied in "${!prefix_trees[@]}"; do
        if [[ ${prefix_trees[applied]} == "$current_tree" ]]; then
            if (( applied < ${#patch_series[@]} )); then
                printf 'ART com %d patches. Aplicando: %s\n' "$applied" \
                    "${patch_series[*]:applied}"
                git -C art apply --index --whitespace=error-all "${patch_series[@]:applied}"
            fi
            break
        fi
    done
fi
if [[ $(git -C art write-tree) != "$expected_tree" ]] ||
   [[ -n $(git -C art ls-files --others --exclude-standard) ]] ||
   ! git -C art diff --quiet; then
    echo 'ART contém mudanças além da série esperada ou aplicação incompleta' >&2
    exit 2
fi

export "${art_env[@]}"
export OUT_DIR=out GOMAXPROCS="$go_procs" NINJA_HIGHMEM_NUM_JOBS="$highmem_jobs"
unset ALLOW_MISSING_DEPENDENCIES SOONG_ALLOW_MISSING_DEPENDENCIES
printf 'Paralelismo: m -j%s, NINJA_HIGHMEM_NUM_JOBS=%s, GOMAXPROCS=%s\n' \
    "$jobs" "$highmem_jobs" "$go_procs"
source build/envsetup.sh
if [[ $mode == platform ]]; then
    lunch "$platform_lunch"
else
    export "${module_env[@]}"
    banchan "${module[@]}"
    test "$(get_build_var TARGET_PRODUCT)" = "$module_product"
fi
test "$(get_build_var TARGET_MAX_PAGE_SIZE_SUPPORTED)" = 16384
test "$(get_build_var TARGET_NO_BIONIC_PAGE_SIZE_MACRO)" = true
if [[ $mode != platform ]]; then
    contribution=$(get_build_var RELEASE_APEX_CONTRIBUTIONS_ART)
    printf 'RELEASE_APEX_CONTRIBUTIONS_ART=%s\n' "$contribution"
    test "$(get_build_var PRODUCT_MODULE_BUILD_FROM_SOURCE)" = true
    if [[ $mode == mainline-graph ]]; then
        m -j"$jobs" nothing
    else
        m -j"$jobs" "${module_targets[@]}"
        sha256sum out/dist/com.android.art.apex
    fi
    exit
fi

m -j"$jobs" "${platform_targets[@]}"
product_out=$(get_build_var PRODUCT_OUT)
payload=$(find "$product_out/system/apex" -maxdepth 1 -type f \
    \( -name 'com.android.art.apex' -o -name 'com.android.art.capex' \) -print -quit)
if [[ -z "$payload" ]]; then
    echo 'não foi encontrada a APEX com.android.art no produto' >&2
    exit 1
fi
sha256sum "$payload"
