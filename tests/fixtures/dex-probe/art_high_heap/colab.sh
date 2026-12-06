#!/usr/bin/env bash
set -euo pipefail
export LC_ALL=C

fail() { printf '%s\n' "$*" >&2; exit 2; }

recipe=$(cd "$(dirname "$0")" && pwd)
root=/content/aether-art-r1
tree=$root/aosp
state=$root/state
repo_revision=97dc5c1bd9527c2abe2183b16a4b7ef037dc34a7
repo_sha256=6cba294d6218bbd4a1500598207b3979c752c7a122aef9429e4d7fef688833b5
repo_url=https://gerrit.googlesource.com/git-repo
legacy_sources_identity=b19f0c3052989cbe21dba95dfcbe25073048a31ad99eec6666bcb9566fc5f68a

case "${1:-}" in
    sync|graph|build|audit|save|restore) command_name=$1; shift ;;
    *) fail "usage: $0 sync [--local-only] [r1 project paths...] | graph | build | audit | save sources|out | restore CHECKPOINT" ;;
esac
[[ $(uname -sm) == 'Linux x86_64' && -d /content ]] || fail 'expected Colab Linux x86-64'
mountpoint -q /content/drive || fail 'mount Google Drive in the notebook first'
[[ -d /content/drive/MyDrive ]] || fail 'MyDrive is unavailable'
[[ ! -L $root && ! -L $tree && ! -L $tree/out ]] || fail 'build paths must be on the local SSD'
mkdir -p "$state" "$root/bin" "$tree"
[[ $(stat -c %d "$root") == "$(stat -c %d /content)" &&
   $(stat -c %d "$tree") == "$(stat -c %d /content)" ]] || fail 'checkout must be on the Colab SSD'
inputs=(colab.sh build-apex.sh mainline-manifest.py audit-apex.sh sources.lock)
input_hashes=$(cd "$recipe" && sha256sum "${inputs[@]}" 000[1234]-*.patch)
identity=$(printf '%s\n' "$input_hashes" | sha256sum | cut -d ' ' -f1)
drive=/content/drive/MyDrive/Aether/art-r1/$identity
mkdir -p "$drive"
drive=$(realpath -- "$drive")
printf 'Checkpoints: %s\n' "$drive"
exec 9>"$root/lock"
flock -n 9 || fail 'another Colab recipe stage is active'
printf '%s\n' "$input_hashes" > "$state/inputs.sha256"

sample_resources() {
    local cgroup
    cgroup=/sys/fs/cgroup$(awk -F: '$1 == "0" {print $3}' /proc/self/cgroup)
    date -Is
    grep -E '^(MemAvailable|SwapFree):' /proc/meminfo
    for metric in memory.current memory.peak memory.max memory.swap.current memory.events; do
        if [[ -r $cgroup/$metric ]]; then
            printf '%s: ' "$metric"
            tr '\n' ' ' < "$cgroup/$metric"
            printf '\n'
        fi
    done
    df -Pk "$tree" "$drive"
}

monitor() {
    while true; do
        sample_resources
        sleep 30
    done
}

run_stage() (
    local stage=$1 monitor_pid status
    shift
    {
        uname -srm
        cat /etc/os-release
        nproc
        git --version
        python3 --version
    } > "$state/$stage.resources.log"
    monitor 9>&- >> "$state/$stage.resources.log" &
    monitor_pid=$!
    trap 'kill "$monitor_pid" 2>/dev/null || true; wait "$monitor_pid" 2>/dev/null || true' EXIT
    set +e
    "$@" 2>&1 | tee "$state/$stage.log"
    status=("${PIPESTATUS[@]}")
    set -e
    sample_resources | tee -a "$state/$stage.resources.log"
    du -sk "$tree/.repo" "$tree/out" 2>/dev/null | tee -a "$state/$stage.resources.log" || true
    if (( status[0] != 0 )); then return "${status[0]}"; fi
    return "${status[1]}"
)

source_digest() { sha256sum "$state/manifest.resolved.xml" | cut -d ' ' -f1; }

save() {
    local kind=$1 dir digest=-
    case "$kind" in
        sources) [[ -d $tree/.repo ]] || fail 'no Repo workspace to save' ;;
        out)
            [[ -d $tree/out && -s $state/manifest.resolved.xml ]] || fail 'no build output to save'
            digest=$(source_digest)
            ;;
        *) fail 'checkpoint kind must be sources or out' ;;
    esac
    dir=$(mktemp -d "$drive/$kind-$(date -u +%Y%m%dT%H%M%SZ)-XXXXXX")
    printf 'Saving %s in %s\n' "$kind" "$dir"
    if [[ $kind == sources ]]; then
        tar -C "$root" --format=posix --exclude=aosp/out -cf - aosp manifest state
    else
        # Preserve patched source mtimes alongside Ninja's output and logs.
        tar -C "$root" --format=posix -cf - aosp/out aosp/art state
    fi | gzip -1 | split -b 2G -d -a 4 - "$dir/part-"
    (cd "$dir" && sha256sum part-* > parts.sha256)
    printf '%s\n%s\n%s\n' "$identity" "$kind" "$digest" > "$dir/complete"
    printf 'Checkpoint complete: %s\n' "$dir"
}

restore() {
    local dir kind checkpoint_identity
    dir=$(realpath -- "$1")
    case "${dir%/*}" in
        "$drive") checkpoint_identity=$identity ;;
        "${drive%/*}/$legacy_sources_identity") checkpoint_identity=$legacy_sources_identity ;;
        *) fail 'checkpoint is from an unsupported recipe version' ;;
    esac
    [[ -f $dir/complete ]] || fail 'checkpoint incomplete'
    mapfile -t header < "$dir/complete"
    [[ ${#header[@]} == 3 && ${header[0]} == "$checkpoint_identity" ]] || fail 'invalid checkpoint header'
    kind=${header[1]}
    [[ $checkpoint_identity == "$identity" || $kind == sources ]] || fail 'only sources can be migrated from the previous recipe'
    case "$kind" in
        sources)
            [[ -z $(ls -A "$tree") && ! -e $root/manifest ]] || fail 'restore sources into a fresh local workspace'
            ;;
        out)
            [[ -s $state/manifest.resolved.xml && ${header[2]} == "$(source_digest)" ]] || fail 'restore the matching source checkpoint first'
            [[ ! -e $tree/out ]] || fail 'restore out into a workspace without local build output'
            ;;
        *) fail 'unknown checkpoint type' ;;
    esac
    (cd "$dir" && sha256sum part-* | cmp - parts.sha256) || fail 'checkpoint parts do not match their checksums'
    cat "$dir"/part-* | gzip -dc | tar -C "$root" --no-same-owner -xf -
    if [[ $kind == out ]]; then
        # Regenerate the index in the restored Repo Git directory without
        # rewriting the source files. build-apex verifies its exact tree.
        git -C "$tree/art" add -A
    fi
    if [[ $checkpoint_identity != "$identity" ]]; then
        rm -f "$state/graph.sha256"
        printf '%s\n' 'Run sync --local-only to migrate the restored checkout before graph.'
    fi
    printf '%s\n' "$input_hashes" > "$state/inputs.sha256"
    printf 'Restored %s to %s\n' "$kind" "$root"
}

sync_sources() {
    local launcher=$root/bin/repo status=0
    local -a extra sync_mode=()
    if [[ ${1:-} == --local-only ]]; then
        [[ -s $state/manifest.resolved.xml ]] || fail 'local-only sync requires a completed source checkout'
        sync_mode=(-l)
        shift
    fi
    if [[ ! -x $launcher ]]; then
        curl -fsSL --retry 3 --max-time 60 "$repo_url/+/$repo_revision/repo?format=TEXT" | base64 -d > "$launcher"
        printf '%s  %s\n' "$repo_sha256" "$launcher" | sha256sum -c -
        chmod +x "$launcher"
    fi
    printf '%s  %s\n' "$repo_sha256" "$launcher" | sha256sum -c -
    mkdir -p "$root/manifest"
    git -C "$root/manifest" init -qb main
    # Regenerate even for existing workspaces so a recipe update takes effect.
    (cat "$state/extra.paths" 2>/dev/null || true; if (( $# )); then printf '%s\n' "$@"; fi) |
        sort -u > "$state/extra.paths.next"
    mapfile -t extra < "$state/extra.paths.next"
    python3 "$recipe/mainline-manifest.py" "${extra[@]}" > "$state/selection.xml.next"
    mv "$state/extra.paths.next" "$state/extra.paths"
    mv "$state/selection.xml.next" "$state/selection.xml"
    cp "$state/selection.xml" "$root/manifest/default.xml"
    git -C "$root/manifest" add default.xml
    if ! git -C "$root/manifest" diff --cached --quiet; then
        GIT_AUTHOR_DATE=2024-09-03T00:00:00Z GIT_COMMITTER_DATE=2024-09-03T00:00:00Z \
            git -C "$root/manifest" -c user.name=Aether -c user.email=aether@example.invalid commit -qm 'Select ART projects at Android 15 r1'
    fi
    cd "$tree"
    "$launcher" init -u "file://$root/manifest" -b main --depth=1 --manifest-depth=1 \
        --no-tags --no-clone-bundle --no-use-superproject --repo-url="$repo_url" \
        --repo-rev=refs/tags/v2.54 </dev/null
    [[ $(git -C .repo/repo rev-parse HEAD) == "$repo_revision" ]] || fail 'unexpected Repo revision'
    cmp .repo/manifests/default.xml "$state/selection.xml"
    rm -f "$state/manifest.resolved.xml" "$state/graph.sha256"
    run_stage sync timeout --signal=INT --kill-after=2m "${AETHER_SYNC_WINDOW:-2h}" \
        "$launcher" sync -c -j2 --no-tags --no-clone-bundle --no-use-superproject --fail-fast "${sync_mode[@]}" || status=$?
    if (( status == 0 )); then
        "$launcher" manifest -r -o "$state/manifest.resolved.xml"
    elif (( status != 124 )); then
        return "$status"
    fi
    save sources
    return "$status"
}

case "$command_name" in
    sync) sync_sources "$@" ;;
    graph)
        [[ $# == 0 && -s $state/manifest.resolved.xml ]] || fail 'complete sync first'
        run_stage graph "$recipe/build-apex.sh" "$tree" mainline-graph
        source_digest > "$state/graph.sha256"
        ;;
    build)
        [[ $# == 0 && -s $state/graph.sha256 && $(cat "$state/graph.sha256") == "$(source_digest)" ]] || fail 'validate the current graph first'
        status=0
        run_stage build timeout --signal=INT --kill-after=2m "${AETHER_BUILD_WINDOW:-90m}" \
            "$recipe/build-apex.sh" "$tree" mainline-apex || status=$?
        if (( status == 0 || status == 124 )); then save out; fi
        exit "$status"
        ;;
    audit)
        [[ $# == 0 ]] || fail 'audit takes no arguments'
        run_stage audit "$recipe/audit-apex.sh" "$tree" "$state" "$drive"
        ;;
    save) [[ $# == 1 ]] || fail 'specify sources or out'; save "$1" ;;
    restore) [[ $# == 1 ]] || fail 'specify the checkpoint directory'; restore "$1" ;;
esac
