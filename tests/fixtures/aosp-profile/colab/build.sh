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
flock -n 8 || { echo "another recipe stage holds $state/lock; stop it before running $mode" >&2; exit 1; }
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
# Every project except the adapted ART must be clean apart from the recipe's own
# Finder markers (Car and recorded consumer pruning), lint baselines and R8 rules.
.repo/repo/repo forall -e -c '
    case "$REPO_PATH" in art) exit 0 ;; esac
    git status --porcelain=v1 --untracked-files=all | while IFS= read -r line; do
        printf "%s\t%s\n" "$REPO_PATH" "$line"
    done' > "$state/status.tsv"
python3 "$here/workspace.py" status "$tree" "$state" < "$state/status.tsv"
# Both a fresh 250-project selection and a larger synchronized checkout use the
# same compile classpath. Keep the synchronized Car repository intact.
python3 "$here/car_sdk.py" "$tree" "$state/resolved.xml"
python3 "$here/workspace.py" product "$tree" "$state/resolved.xml"
# The prebuilt SDK jar has no transitive libs: give the strict system server R8 the
# r1 library jars that the SDK built from source supplies (workspace.py).
python3 "$here/workspace.py" r8 "$tree" "$state"
resources=$(python3 "$art/colab/resources.py" build --auto)
eval "$resources"
source "$art/colab/build.env"
export "${art_env[@]}" "${module_env[@]}"
export OUT_DIR=out GOMAXPROCS="$AETHER_GO_PROCS" NINJA_HIGHMEM_NUM_JOBS="$AETHER_HIGHMEM_JOBS"
unset ALLOW_MISSING_DEPENDENCIES SOONG_ALLOW_MISSING_DEPENDENCIES UNBUNDLED_BUILD_SDKS_FROM_SOURCE
source build/envsetup.sh
# module_arm64 builds the SDK from source once frameworks/base exists, which pulls
# the stubs of every mainline module. The local product differs only there.
# r1 banchan hardcodes trunk_staging; select the AP3A flags used by the Mac fixture.
lunch aether_m05_arm64-ap3a-userdebug
# The r1 product's APEX roots: base_system.mk installs com.android.extservices (sminus).
export TARGET_BUILD_APPS='com.android.permission com.android.extservices com.android.adservices'
[[ $(get_build_var TARGET_ARCH) == arm64 && $TARGET_RELEASE == ap3a ]]
[[ $(get_build_var TARGET_BUILD_USE_PREBUILT_SDKS) == true ]]
[[ $(get_build_var TARGET_DEVICE) == module_arm64 ]]
sha256sum prebuilts/sdk/current/system/android.jar
rounds=${AETHER_PRUNE_ROUNDS:-25}
for ((round = 1; ; round++)); do
    soong_log="$state/soong-$(date -u +%Y%m%dT%H%M%SZ)-$round.log"
    if timeout --signal=INT --kill-after=2m "$AETHER_WINDOW" build/soong/soong_ui.bash --make-mode \
            -j"$AETHER_JOBS" nothing 2>&1 | tee "$soong_log"; then
        break
    fi
    # Fails closed on timeouts, required directories and unrecognized diagnostics.
    (( round < rounds ))
    python3 "$here/workspace.py" prune "$tree" "$state" "$soong_log"
done
echo "Soong analysis completed after $round round(s); pruned directories:"
cat "$state/pruned.tsv" 2>/dev/null || true
python3 "$here/inputs.py" edges "$tree" > "$state/edges.tsv.tmp"
mv "$state/edges.tsv.tmp" "$state/edges.tsv"
mapfile -t targets < <(cut -f3 "$state/edges.tsv")
ninja=prebuilts/build-tools/linux-x86/bin/ninja
"$ninja" -n -f out/combined-aether_m05_arm64.ninja "${targets[@]}" > "$state/ninja-plan.log"
wc -l "$state/ninja-plan.log"
cp "$state/ninja-plan.log" "$exports/plan-$(sha256sum "$state/resolved.xml" | cut -c1-16).log"
[[ $mode == build ]] || exit 0
# Lots 1 to 3: one APEX root each, in the order of edges.tsv. Building the signed
# APEX builds its members; each lot then exports the root and its members. A lot
# whose marker names the same manifest and edges is complete and is skipped on resume.
manifest_sha=$(sha256sum "$state/resolved.xml" | cut -c1-64)
mapfile -t lots < <(awk -F'\t' '$1 == $2 { print $1 }' "$state/edges.tsv")
for apex in "${lots[@]}"; do
    marker="$state/lot-$apex.done"
    expected="$manifest_sha $(awk -F'\t' -v a="$apex" '$1 == a' "$state/edges.tsv" | sha256sum | cut -c1-64)"
    if [[ -f $marker && $(cat "$marker") == "$expected" ]]; then
        echo "lot $apex already exported"
        continue
    fi
    edge=$(awk -F'\t' -v a="$apex" '$1 == a && $2 == a { print $3 }' "$state/edges.tsv")
    # Metalava lints @RequiresPermission against the published SDK, which lacks the
    # r1 @FlaggedApi permission fields. workspace.py appends metalava's own baseline
    # entries for exactly those and fails closed on any other failure or timeout.
    for ((attempt = 1; ; attempt++)); do
        build_log="$state/build-$apex-$(date -u +%Y%m%dT%H%M%SZ)-$attempt.log"
        if timeout --signal=INT --kill-after=2m "$AETHER_WINDOW" build/soong/soong_ui.bash --make-mode \
                -j"$AETHER_JOBS" "$edge" < /dev/null 2>&1 | tee "$build_log"; then
            break
        fi
        (( attempt < 3 ))
        python3 "$here/workspace.py" baseline "$tree" "$state" "$build_log"
    done
    while IFS=$'\t' read -r owner module member; do
        [[ $owner == "$apex" && $module != "$apex" ]] || continue
        python3 "$here/export.py" save "$tree" "$state" "$exports" "$module" "$member"
    done < "$state/edges.tsv"
    python3 "$here/export.py" save-apex "$tree" "$state" "$exports" "$apex" "$edge"
    echo "$expected" > "$marker.tmp"
    mv "$marker.tmp" "$marker"
done
# Lot 4: index every export of this manifest after reading it back from Drive.
python3 "$here/export.py" index "$exports" "$state/resolved.xml" $(cut -f2 "$state/edges.tsv")
