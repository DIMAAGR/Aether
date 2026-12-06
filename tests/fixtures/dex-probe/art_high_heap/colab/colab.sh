#!/usr/bin/env bash
# Receita Colab da APEX ART de heap alto. `colab.sh --help` lista as opções.
#
# Identidade dos insumos: build.env, perfil, gerador do manifesto,
# sources.lock e patches. Nomeia o diretório dos checkpoints no Drive.
# Versão da receita: scripts de orquestração, medição e auditoria.
# Configuração operacional: paralelismo, compressão e janelas. Não entra
# na identidade. Checkpoints de receitas anteriores entram pelos aliases
# do perfil. O caminho de --dry-run roda no bash 3.2 e não altera nada.
set -euo pipefail
export LC_ALL=C

fail() { printf '%s\n' "$*" >&2; exit 2; }

colab=$(cd "$(dirname "$0")" && pwd)
root=${AETHER_ROOT:-/content/aether-art-r1}
tree=$root/aosp
state=$root/state
metrics=$state/metrics
art_r1=/content/drive/MyDrive/Aether/art-r1
repo_revision=97dc5c1bd9527c2abe2183b16a4b7ef037dc34a7
repo_sha256=6cba294d6218bbd4a1500598207b3979c752c7a122aef9429e4d7fef688833b5
repo_url=https://gerrit.googlesource.com/git-repo
checkpoint_format=2

config=$(python3 "$colab/resources.py" "$@") || exit $?
eval "$config"
if [[ -z $AETHER_PROFILE && -s $state/recipe.json ]]; then
    AETHER_PROFILE=$(python3 -c 'import json, sys; print(json.load(open(sys.argv[1]))["perfil"])' \
        "$state/recipe.json")
fi
[[ -n $AETHER_PROFILE ]] || fail 'new workspace: choose --profile export or --profile mainline'
info=$(python3 "$colab/identity.py" "$AETHER_PROFILE") || exit $?
eval "$info"
identity=$AETHER_INPUTS_IDENTITY

# Relação de uma identidade com o perfil: própria ou alias.
relation_of() {
    local wanted=$1 row id relation kinds origin
    if [[ $wanted == "$identity" ]]; then
        printf 'own sources,out %s\n' "$AETHER_PROFILE"
        return 0
    fi
    for row in ${AETHER_ALIASES[@]+"${AETHER_ALIASES[@]}"}; do
        read -r id relation kinds origin <<< "$row"
        if [[ $id == "$wanted" ]]; then
            printf '%s %s %s\n' "$relation" "$kinds" "$origin"
            return 0
        fi
    done
    return 1
}

workspace_identity() {
    [[ -s $state/inputs.sha256 ]] || return 0
    python3 -c 'import hashlib, sys; print(hashlib.sha256(open(sys.argv[1], "rb").read()).hexdigest())' \
        "$state/inputs.sha256"
}

recipe_json() {
    python3 -c 'import json, sys
keys = ("perfil", "identidade_insumos", "versao_receita", "formato_checkpoint")
print(json.dumps(dict(zip(keys, sys.argv[1:3] + [sys.argv[3], int(sys.argv[4])])), ensure_ascii=False))' \
        "$AETHER_PROFILE" "$identity" "$AETHER_RECIPE_VERSION" "$checkpoint_format"
}

build_env=(AETHER_PROFILE="$AETHER_PROFILE" AETHER_JOBS="$AETHER_JOBS"
           AETHER_HIGHMEM_JOBS="$AETHER_HIGHMEM_JOBS" AETHER_GO_PROCS="$AETHER_GO_PROCS")

if (( AETHER_DRY_RUN )); then
    current=$(workspace_identity)
    if [[ -z $current ]]; then
        relation='sem checkout'
    elif ! relation=$(relation_of "$current"); then
        relation="incompatível ($current)"
    fi
    printf 'Perfil: %s\nIdentidade dos insumos: %s\nVersão da receita: %s\n' \
        "$AETHER_PROFILE" "$identity" "$AETHER_RECIPE_VERSION"
    printf 'Formato de checkpoint: %s\nCheckpoints: %s/%s\nWorkspace: %s (%s)\n' \
        "$checkpoint_format" "$art_r1" "$identity" "$root" "$relation"
    printf 'Aliases:\n'
    for row in ${AETHER_ALIASES[@]+"${AETHER_ALIASES[@]}"}; do printf '  %s\n' "$row"; done
    case $AETHER_COMMAND in
        sync) printf 'Executaria: repo sync -c -j%s%s, janela %s\n' "$AETHER_SYNC_JOBS" \
                  "$( (( AETHER_LOCAL_ONLY )) && printf ' -l')" "$AETHER_WINDOW" ;;
        graph|build) printf 'Executaria: %s build-apex.sh %s mainline-%s%s\n' "${build_env[*]}" "$tree" \
                         "$( [[ $AETHER_COMMAND == graph ]] && echo graph || echo apex)" \
                         "${AETHER_WINDOW:+, janela $AETHER_WINDOW}" ;;
        save) printf 'Executaria: tar | %s -%s%s | split 2G\n' "$AETHER_COMPRESSOR" \
                  "$AETHER_COMPRESSION_LEVEL" \
                  "$( [[ $AETHER_COMPRESSOR == pigz ]] && printf ' -p %s' "$AETHER_COMPRESSION_JOBS")" ;;
    esac
    printf 'Configuração:\n'
    python3 -c 'import json, sys; print(json.dumps(json.loads(sys.argv[1]), ensure_ascii=False, indent=2))' \
        "$AETHER_CONFIG_JSON"
    exit 0
fi

[[ $(uname -sm) == 'Linux x86_64' && -d /content ]] || fail 'expected Colab Linux x86-64'
mountpoint -q /content/drive || fail 'mount Google Drive in the notebook first'
[[ -d /content/drive/MyDrive ]] || fail 'MyDrive is unavailable'
[[ ! -L $root && ! -L $tree && ! -L $tree/out ]] || fail 'build paths must be on the local SSD'
mkdir -p "$state" "$root/bin" "$tree"
[[ $(stat -c %d "$root") == "$(stat -c %d /content)" &&
   $(stat -c %d "$tree") == "$(stat -c %d /content)" ]] || fail 'checkout must be on the Colab SSD'
drive=$art_r1/$identity
mkdir -p "$drive"
drive=$(realpath -- "$drive")
art_r1=${drive%/*}
printf 'Checkpoints: %s\nReceita: %s\n' "$drive" "$AETHER_RECIPE_VERSION"
exec 9>"$root/lock"
flock -n 9 || fail 'another Colab recipe stage is active'
cgroup=/sys/fs/cgroup$(awk -F: '$1 == "0" {print $3}' /proc/self/cgroup 2>/dev/null || true)

# Assume o workspace restaurado ou criado por uma receita compatível.
adopt_workspace() {
    local current line relation kinds origin
    current=$(workspace_identity)
    if [[ -n $current ]]; then
        line=$(relation_of "$current") || fail "workspace from an unsupported recipe: $current"
        read -r relation kinds origin <<< "$line"
        case $relation in
            same) printf 'Workspace adotado de %s, mesmos insumos.\n' "$origin" ;;
            prefix)
                # O grafo validado não inclui o restante da série de patches.
                rm -f "$state/graph.sha256"
                printf 'Workspace adotado de %s. Run graph to apply the remaining patches before build.\n' "$origin"
                ;;
            migrate)
                rm -f "$state/graph.sha256"
                printf 'Workspace adotado de %s. Run sync --local-only to migrate the restored checkout before graph.\n' "$origin"
                ;;
        esac
    fi
    printf '%s' "$AETHER_INPUTS_LISTING" > "$state/inputs.sha256"
    recipe_json > "$state/recipe.json"
}
adopt_workspace

sample_resources() {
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

# Amostra a memória a cada 2 s e o resumo de recursos a cada 30 s.
sampler() {
    local samples=$1 resources=$2 count=0
    while :; do
        awk -v t="$EPOCHREALTIME" '
            /^MemTotal:/ {total = $2} /^MemAvailable:/ {available = $2}
            /^SwapTotal:/ {swap = $2} /^SwapFree:/ {swap_free = $2}
            END {printf "%s\t%d\t%d\t%d", t, total, total - available, swap - swap_free}
        ' /proc/meminfo >> "$samples"
        printf '\t%s\n' "$(cat "$cgroup/memory.current" 2>/dev/null || echo -)" >> "$samples"
        if (( count % 15 == 0 )); then sample_resources >> "$resources"; fi
        count=$((count + 1))
        sleep 2
    done
}

run_stage() (
    local stage=$1 run base sampler_pid start end status
    local -a plain=()
    shift
    run=$stage-$(date -u +%Y%m%dT%H%M%SZ)
    base=$metrics/$run
    mkdir -p "$metrics"
    printf '%s\n' "$AETHER_CONFIG_JSON" > "$base.config.json"
    recipe_json > "$base.recipe.json"
    python3 "$colab/metrics.py" begin --out "$tree/out" > "$base.ninja-before.tsv"
    : > "$base.memory.tsv"
    {
        uname -srm
        cat /etc/os-release
        nproc
        git --version
        python3 --version
        printf '%s\n' "$AETHER_CONFIG_JSON"
    } > "$base.resources.log"
    case $stage in
        sync|graph|build|audit) plain=(--plain "$state/$stage.log"); : > "$state/$stage.log" ;;
    esac
    sampler "$base.memory.tsv" "$base.resources.log" 9>&- &
    sampler_pid=$!
    trap 'kill "$sampler_pid" 2>/dev/null || true; wait "$sampler_pid" 2>/dev/null || true' EXIT
    start=$EPOCHREALTIME
    set +e
    (set -e; "$@") 2>&1 | python3 -u "$colab/metrics.py" tee --stamped "$base.log" "${plain[@]}"
    status=("${PIPESTATUS[@]}")
    set -e
    end=$EPOCHREALTIME
    kill "$sampler_pid" 2>/dev/null || true
    wait "$sampler_pid" 2>/dev/null || true
    sample_resources | tee -a "$base.resources.log"
    du -sk "$tree/.repo" "$tree/out" 2>/dev/null | tee -a "$base.resources.log" || true
    python3 "$colab/metrics.py" end --label "$stage" --run "$run" --status "${status[0]}" \
        --start "$start" --end "$end" --log "$base.log" --samples "$base.memory.tsv" \
        --ninja-before "$base.ninja-before.tsv" --out "$tree/out" \
        --cgroup-peak "$(cat "$cgroup/memory.peak" 2>/dev/null || echo -)" \
        --recipe "$base.recipe.json" --config "$base.config.json" --output "$base.json" ||
        printf 'aviso: relatório de métricas indisponível para %s\n' "$run" >&2
    if (( ${#plain[@]} )); then cp "$base.resources.log" "$state/$stage.resources.log"; fi
    { mkdir -p "$drive/metrics" && cp "$base".* "$drive/metrics/"; } ||
        printf 'aviso: métricas de %s não copiadas para o Drive\n' "$run" >&2
    if (( status[0] != 0 )); then return "${status[0]}"; fi
    return "${status[1]}"
)

source_digest() { sha256sum "$state/manifest.resolved.xml" | cut -d ' ' -f1; }

save_checkpoint() {
    local kind=$1 dir digest=-
    local -a compress
    case "$kind" in
        sources) [[ -d $tree/.repo ]] || fail 'no Repo workspace to save' ;;
        out)
            [[ -d $tree/out && -s $state/manifest.resolved.xml ]] || fail 'no build output to save'
            digest=$(source_digest)
            ;;
        *) fail 'checkpoint kind must be sources or out' ;;
    esac
    if [[ $AETHER_COMPRESSOR == pigz ]]; then
        compress=(pigz "-$AETHER_COMPRESSION_LEVEL" -p "$AETHER_COMPRESSION_JOBS")
    else
        compress=(gzip "-$AETHER_COMPRESSION_LEVEL")
    fi
    dir=$(mktemp -d "$drive/$kind-$(date -u +%Y%m%dT%H%M%SZ)-XXXXXX")
    printf 'Saving %s in %s with %s\n' "$kind" "$dir" "${compress[*]}"
    # As métricas da própria etapa mudam durante o tar e ficam fora.
    # Cada passo é conferido explicitamente: `complete` só é escrito no fim.
    if [[ $kind == sources ]]; then
        tar -C "$root" --format=posix --exclude=aosp/out --exclude=state/metrics -cf - aosp manifest state
    else
        # Preserve patched source mtimes alongside Ninja's output and logs.
        tar -C "$root" --format=posix --exclude=state/metrics -cf - aosp/out aosp/art state
    fi | "${compress[@]}" | split -b 2G -d -a 4 - "$dir/part-" || fail "checkpoint stream failed: $dir"
    (cd "$dir" && sha256sum part-* > parts.sha256) || fail "checkpoint checksums failed: $dir"
    python3 -c 'import json, sys
recipe, config = json.loads(sys.argv[1]), json.loads(sys.argv[2])
print(json.dumps({"formato": recipe["formato_checkpoint"], "fluxo": "tar posix, gzip, partes de 2 GiB",
    "compressor": sys.argv[3], "nivel": int(sys.argv[4]), "threads": int(sys.argv[5]),
    "tipo": sys.argv[6], "manifesto_sha256": sys.argv[7], "receita": recipe,
    "configuracao": config}, ensure_ascii=False, indent=2))' \
        "$(recipe_json)" "$AETHER_CONFIG_JSON" "$AETHER_COMPRESSOR" "$AETHER_COMPRESSION_LEVEL" \
        "$AETHER_COMPRESSION_JOBS" "$kind" "$digest" > "$dir/checkpoint.json" ||
        fail "checkpoint metadata failed: $dir"
    printf '%s\n%s\n%s\n' "$identity" "$kind" "$digest" > "$dir/complete"
    printf 'Checkpoint complete: %s\n' "$dir"
}

# Formato 1 (receitas anteriores) e 2 têm o mesmo fluxo gzip. O formato 2
# acrescenta checkpoint.json com compressor, receita e configuração.
restore_checkpoint() {
    local dir parent kind line relation kinds origin
    local -a header decompress=(gzip -dc)
    dir=$(realpath -- "$1")
    parent=${dir%/*}
    [[ ${parent%/*} == "$art_r1" ]] || fail "checkpoint outside $art_r1"
    line=$(relation_of "${parent##*/}") || fail 'checkpoint is from an unsupported recipe version'
    read -r relation kinds origin <<< "$line"
    [[ -f $dir/complete ]] || fail 'checkpoint incomplete'
    mapfile -t header < "$dir/complete"
    [[ ${#header[@]} == 3 && ${header[0]} == "${parent##*/}" ]] || fail 'invalid checkpoint header'
    kind=${header[1]}
    [[ ,$kinds, == *,"$kind",* ]] || fail "profile $AETHER_PROFILE does not accept $kind checkpoints from $origin"
    if [[ -e $dir/checkpoint.json ]]; then
        python3 -c 'import json, sys; sys.exit(json.load(open(sys.argv[1]))["formato"] != 2)' \
            "$dir/checkpoint.json" || fail 'unsupported checkpoint format'
    fi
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
    if command -v pigz > /dev/null; then decompress=(pigz -dc); fi
    printf 'Restoring %s (%s, %s) with %s\n' "$dir" "$relation" "$origin" "${decompress[*]}"
    cat "$dir"/part-* | "${decompress[@]}" | tar -C "$root" --no-same-owner -xf - ||
        fail 'checkpoint extraction failed'
    if [[ $kind == out ]]; then
        # Regenerate the index in the restored Repo Git directory without
        # rewriting the source files. build-apex verifies its exact tree.
        git -C "$tree/art" add -A || fail 'could not rebuild the ART index'
    fi
    adopt_workspace
    printf 'Restored %s to %s\n' "$kind" "$root"
}

sync_sources() {
    local launcher=$root/bin/repo status=0
    local -a extra sync_mode=()
    if (( AETHER_LOCAL_ONLY )); then
        [[ -s $state/manifest.resolved.xml ]] || fail 'local-only sync requires a completed source checkout'
        sync_mode=(-l)
    fi
    if [[ ! -x $launcher ]]; then
        curl -fsSL --retry 3 --max-time 60 "$repo_url/+/$repo_revision/repo?format=TEXT" | base64 -d > "$launcher"
        printf '%s  %s\n' "$repo_sha256" "$launcher" | sha256sum -c -
        chmod +x "$launcher"
    fi
    printf '%s  %s\n' "$repo_sha256" "$launcher" | sha256sum -c -
    mkdir -p "$root/manifest"
    git -C "$root/manifest" init -qb main
    # Regenerate even for existing workspaces so a profile change takes effect.
    # Keep prior additions when retrying after a concrete missing dependency.
    (cat "$state/extra.paths" 2>/dev/null || true; if (( $# )); then printf '%s\n' "$@"; fi) |
        sort -u > "$state/extra.paths.next"
    mapfile -t extra < "$state/extra.paths.next"
    python3 "${colab%/*}/$AETHER_MANIFEST" ${extra[@]+"${extra[@]}"} > "$state/selection.xml.next"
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
    run_stage sync timeout --signal=INT --kill-after=2m "$AETHER_WINDOW" \
        "$launcher" sync -c -j"$AETHER_SYNC_JOBS" --no-tags --no-clone-bundle --no-use-superproject \
        --fail-fast ${sync_mode[@]+"${sync_mode[@]}"} || status=$?
    if (( status == 0 )); then
        "$launcher" manifest -r -o "$state/manifest.resolved.xml"
    elif (( status != 124 )); then
        return "$status"
    fi
    run_stage save save_checkpoint sources
    return "$status"
}

case "$AETHER_COMMAND" in
    sync) sync_sources ${AETHER_ARGS[@]+"${AETHER_ARGS[@]}"} ;;
    graph)
        [[ -s $state/manifest.resolved.xml ]] || fail 'complete sync first'
        run_stage graph env "${build_env[@]}" "$colab/build-apex.sh" "$tree" mainline-graph
        source_digest > "$state/graph.sha256"
        ;;
    build)
        [[ -s $state/graph.sha256 && $(cat "$state/graph.sha256") == "$(source_digest)" ]] || fail 'validate the current graph first'
        status=0
        run_stage build timeout --signal=INT --kill-after=2m "$AETHER_WINDOW" \
            env "${build_env[@]}" "$colab/build-apex.sh" "$tree" mainline-apex || status=$?
        if (( status == 0 || status == 124 )); then run_stage save save_checkpoint out; fi
        exit "$status"
        ;;
    audit)
        run_stage audit "${colab%/*}/audit-apex.sh" "$tree" "$state" "$drive"
        # audit-apex.sh fica inalterado. A procedência da receita acompanha os artefatos.
        artifacts=$(sed -n 's/^Artifacts: //p' "$state/audit.log" | tail -n 1)
        [[ -d $artifacts ]] || fail 'audit did not report its artifacts directory'
        recipe_json > "$artifacts/recipe.json"
        printf '%s\n' "$AETHER_CONFIG_JSON" > "$artifacts/config.json"
        printf '%s' "$AETHER_INPUTS_LISTING" > "$artifacts/inputs.sha256"
        ;;
    save) run_stage save save_checkpoint "${AETHER_ARGS[0]}" ;;
    restore) run_stage restore restore_checkpoint "${AETHER_ARGS[0]}" ;;
esac
