#!/usr/bin/env bash
# Resume in the AET-023/024 SSD workspace. Drive checkpoints of ART are read-only.
set -eo pipefail
export PYTHONDONTWRITEBYTECODE=1
here=$(cd "$(dirname "$0")" && pwd)
art=$(cd "$here/../../dex-probe/art_high_heap" && pwd)
root=/content/aether-art-r1
tree=$root/aosp
state=$root/m05-state
drive=/content/drive/MyDrive/Aether/art-r1
exports=/content/drive/MyDrive/Aether/m05-r1
base=b56284d6527c9091d4489e932f8d2cbfe91954baf56caa0d0754ff07e9246fa6
mode=${1:?use inventory, restore, sync, plan or build}
shift
[[ $(uname -sm) == 'Linux x86_64' ]]
[[ -d $drive ]]
python3 "$here/inputs.py" inventory "$drive"
if [[ $mode == inventory ]]; then
    df -h /content "$drive"
    free -h
    exit
fi
mkdir -p "$state" "$exports"
exec 8>"$state/lock"
flock -n 8
log="$exports/$mode-$(date -u +%Y%m%dT%H%M%SZ).log"
exec > >(tee "$log") 2>&1
if [[ $mode == restore ]]; then
    source_cp="$drive/b19f0c3052989cbe21dba95dfcbe25073048a31ad99eec6666bcb9566fc5f68a/sources-20261205T122707Z-hkva0M"
    out_cp="$drive/04bbade57ec919382be70b4a2fd79882dfc4e1827a572b01df0132374025056e/out-20261206T175637Z-V809Zj"
    if [[ ! -d $tree/.repo ]]; then "$art/colab/colab.sh" restore --profile export "$source_cp"; fi
    if [[ ! -f $root/state/manifest.resolved.xml ]]; then
        "$tree/.repo/repo/repo" --version >/dev/null
        (cd "$tree"; .repo/repo/repo manifest -r -o "$state/original.xml")
        echo "$base  $state/original.xml" | sha256sum -c
        cp "$state/original.xml" "$root/state/manifest.resolved.xml"
    fi
    if [[ ! -d $tree/out ]]; then "$art/colab/colab.sh" restore --profile export "$out_cp"; fi
    # The previous restore incident requires the existing AET-024 reconciliation
    # procedure for partial tar extraction. A directory alone is not proof of success.
    echo "d07ebc3194d25ab0a88a5b10d5c595dfc1e36120c1c7808baf3e5e59dce7733d  $tree/out/dist/com.android.art.apex" | sha256sum -c
    test -s "$tree/out/.ninja_log"
    exit
fi
cd "$tree"
[[ -x .repo/repo/repo && -s out/.ninja_log ]]
echo "d07ebc3194d25ab0a88a5b10d5c595dfc1e36120c1c7808baf3e5e59dce7733d  out/dist/com.android.art.apex" | sha256sum -c
# Fail closed on an incomplete or unrelated restored workspace. Keep the known
# staged ART adaptation while reusing the original product's object files.
echo "$base  $root/state/manifest.resolved.xml" | sha256sum -c
case "$(git -C art write-tree)" in
    f1ad748216822d97bd1e78fba70bdf653b2a1a7f)
        git -C art diff --quiet
        git -C art apply --index --whitespace=error-all "$art/0004-large-object-bitmap-base.patch"
        ;;
esac
[[ $(git -C art write-tree) == b3f13f49b5e988cd46f692420bef4afd593415db ]]
git -C art diff --quiet
[[ -z $(git -C art ls-files --others --exclude-standard) ]]
if [[ $mode == sync ]]; then
    resources=$(python3 "$art/colab/resources.py" sync --auto)
    eval "$resources"
    if [[ -e $state/additions.xml ]]; then
        mapfile -t prior < <(python3 -c 'import sys, xml.etree.ElementTree as E; print("\n".join(p.get("path",p.get("name")) for p in E.parse(sys.argv[1]).getroot()))' "$state/additions.xml")
    else
        prior=()
    fi
    python3 "$here/inputs.py" additions "$drive" "$state/additions.xml.tmp" "${prior[@]}" "$@"
    mv "$state/additions.xml.tmp" "$state/additions.xml"
    mkdir -p .repo/local_manifests
    cp "$state/additions.xml" .repo/local_manifests/aether-m05.xml.tmp
    mv .repo/local_manifests/aether-m05.xml.tmp .repo/local_manifests/aether-m05.xml
    mapfile -t added < <(python3 -c 'import sys, xml.etree.ElementTree as E; print("\n".join(p.get("path",p.get("name")) for p in E.parse(sys.argv[1]).getroot()))' "$state/additions.xml")
    # Fetch only the new projects. Existing checkout, adapted ART, out and Ninja logs stay in place.
    timeout --signal=INT --kill-after=2m "$AETHER_WINDOW" .repo/repo/repo sync -c --no-tags \
        --no-clone-bundle --no-use-superproject --fail-fast -j"$AETHER_SYNC_JOBS" "${added[@]}"
    .repo/repo/repo manifest -r -o "$state/resolved.xml.tmp"
    python3 "$here/export.py" revisions "$root/state/manifest.resolved.xml" "$state/resolved.xml.tmp" "$state/additions.xml"
    mv "$state/resolved.xml.tmp" "$state/resolved.xml"
    exit
fi
[[ $mode == plan || $mode == build ]]
[[ $# == 0 && -s $state/resolved.xml ]]
.repo/repo/repo manifest -r -o "$state/actual.xml"
cmp "$state/resolved.xml" "$state/actual.xml"
python3 "$here/export.py" revisions "$root/state/manifest.resolved.xml" "$state/resolved.xml" "$state/additions.xml"
.repo/repo/repo forall -e -c '
    case "$REPO_PATH" in
        art) exit 0 ;;
        packages/services/Car)
            git diff --cached --quiet || exit 1
            set -- . ":(top,exclude,literal).find-ignore" ;;
        *) set -- . ;;
    esac
    changes=$(git status --porcelain --untracked-files=normal -- "$@") && test -z "$changes"'
# Both a fresh 250-project selection and the original 251-project checkout
# use the same compile classpath. Keep the synchronized Car repository intact.
python3 "$here/car_sdk.py" "$tree" "$state/resolved.xml"
resources=$(python3 "$art/colab/resources.py" build --auto)
eval "$resources"
source "$art/colab/build.env"
export "${art_env[@]}" "${module_env[@]}"
export OUT_DIR=out GOMAXPROCS="$AETHER_GO_PROCS" NINJA_HIGHMEM_NUM_JOBS="$AETHER_HIGHMEM_JOBS"
unset ALLOW_MISSING_DEPENDENCIES SOONG_ALLOW_MISSING_DEPENDENCIES
source build/envsetup.sh
# r1 banchan hardcodes trunk_staging. Preserve module_arm64 but select the
# actual AP3A flags used by the Mac fixture, then request the three source APEXes.
lunch module_arm64-ap3a-userdebug
export TARGET_BUILD_APPS='com.android.permission com.android.extservices_tplus com.android.adservices'
[[ $(get_build_var TARGET_ARCH) == arm64 && $TARGET_RELEASE == ap3a ]]
timeout --signal=INT --kill-after=2m "$AETHER_WINDOW" build/soong/soong_ui.bash --make-mode -j"$AETHER_JOBS" nothing
python3 "$here/inputs.py" edges "$tree" > "$state/edges.tsv"
mapfile -t targets < <(cut -f2 "$state/edges.tsv")
ninja=prebuilts/build-tools/linux-x86/bin/ninja
"$ninja" -n -f out/combined-module_arm64.ninja "${targets[@]}" > "$state/ninja-plan.log"
wc -l "$state/ninja-plan.log"
cp "$state/ninja-plan.log" "$exports/plan-$(sha256sum "$state/resolved.xml" | cut -c1-16).log"
[[ $mode == build ]] || exit 0
while IFS=$'\t' read -r module edge; do
    timeout --signal=INT --kill-after=2m "$AETHER_WINDOW" build/soong/soong_ui.bash --make-mode -j"$AETHER_JOBS" "$edge"
    python3 "$here/export.py" save "$tree" "$state" "$exports" "$module" "$edge"
done < "$state/edges.tsv"
