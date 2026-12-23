#!/bin/sh
# Gera MARCOS.md a partir do roadmap (tarefas de cada marco) e do quadro
# de tarefas (estado e dependências de cada tarefa).
# Uso: tasks/marcos.sh            (reescreve MARCOS.md)
#      tasks/marcos.sh --check    (falha se MARCOS.md estiver desatualizado)
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
roadmap="$root/docs/roadmap/roadmap.md"
board="$root/tasks/README.md"
target="$root/MARCOS.md"

generate() {
    awk -v dir="$root/tasks/" '
    # Extrai todos os trechos que casam com `re` em `s`, separados por espaço.
    function all(s, re,    out) {
        out = ""
        while (match(s, re)) {
            out = out (out == "" ? "" : " ") substr(s, RSTART, RLENGTH)
            s = substr(s, RSTART + RLENGTH)
        }
        return out
    }
    function trim(s) { gsub(/^ +| +$/, "", s); return s }
    # Concluída, ou encerrada com a hipótese medida e refutada.
    function closed(id) { return state[id] ~ /^Concluída([.]|$)/ || state[id] ~ /^Encerrada/ }
    # Subtarefas de uma tarefa: caixas de seleção em qualquer nível do arquivo.
    function subtasks(id,    path, line) {
        sub_count = 0; sub_checked = 0
        path = dir file[id]
        while ((getline line < path) > 0) {
            if (line ~ /^[ \t]*- \[[xX ]\] /) sub_count++
            if (line ~ /^[ \t]*- \[[xX]\] /) sub_checked++
        }
        close(path)
    }
    function bar(pct,    n, i, s) {
        n = int(pct / 5 + 0.5); s = ""
        for (i = 0; i < 20; i++) s = s (i < n ? "█" : "░")
        return s
    }

    # Quadro: | AET-001 | [Título](arquivo.md) | Estado | Dependências |
    FILENAME == ARGV[1] && /^\| AET-[0-9]+ \|/ {
        split($0, c, "|")
        id = trim(c[2])
        cell = trim(c[3])
        title[id] = cell; sub(/^\[/, "", title[id]); sub(/\]\(.*$/, "", title[id])
        file[id] = cell; sub(/^.*\]\(/, "", file[id]); sub(/\)$/, "", file[id])
        state[id] = trim(c[4])
        deps[id] = all(c[5], "AET-[0-9]+([.][12])?")
        next
    }

    # Roadmap: | **M00 · Nome** | Dependência | Evidência | Tarefas |
    FILENAME == ARGV[2] && /^\| \*\*M[0-9.]+ · / {
        split($0, c, "|")
        name = trim(c[2]); gsub(/\*/, "", name)
        n_ms++
        ms_name[n_ms] = name
        ids = all(c[5], "tasks/[0-9]+-")
        gsub(/tasks\//, "AET-", ids); gsub(/-( |$)/, " ", ids)
        ms_tasks[n_ms] = trim(ids)
        next
    }

    END {
        # A stage link carries its own prerequisite, never the whole task.
        file["AET-069.1"] = file["AET-069"] "#preparação"
        file["AET-039.1"] = file["AET-039"] "#isolamento-headless"
        current = 0
        for (m = 1; m <= n_ms; m++) {
            k = split(ms_tasks[m], t, " ")
            total[m] = k; done[m] = 0
            for (i = 1; i <= k; i++) if (closed(t[i])) done[m]++
            pct[m] = k ? int(100 * done[m] / k + 0.5) : 0
            if (!current && done[m] < total[m]) current = m
            sub_total[m] = 0; sub_done[m] = 0
            for (i = 1; i <= k; i++) {
                subtasks(t[i]); sub_total[m] += sub_count; sub_done[m] += sub_checked
            }
        }

        print "# Marcos do Aether"
        print ""
        print "<!-- Gerado por tasks/marcos.sh a partir do roadmap e do quadro de tarefas. Não edite à mão. -->"
        print ""
        print "O percentual de um marco é a fração das tarefas listadas para ele no [roadmap](docs/roadmap/roadmap.md#provas-incrementais) que estão concluídas ou encerradas no [quadro](tasks/README.md). Tarefas condicionais contam como as demais. O marco atual é o primeiro que ainda tem tarefas abertas."
        print ""
        if (current) {
            printf "**Marco atual: %s** — %d%% (%d de %d tarefas)\n\n", ms_name[current], pct[current], done[current], total[current]
            if (sub_total[current])
                printf "Desenvolvimento do marco atual: %d de %d subtarefas marcadas (%d%%). Uma tarefa só conta como concluída depois da validação em lote e do aceite dos critérios, por isso os dois números diferem.\n\n", sub_done[current], sub_total[current], int(100 * sub_done[current] / sub_total[current] + 0.5)
        } else {
            print "**Todos os marcos listados estão concluídos.**"
            print ""
        }

        print "| Marco | Progresso | Concluídas |"
        print "| --- | --- | --- |"
        for (m = 1; m <= n_ms; m++) {
            label = (m == current) ? "**" ms_name[m] "** ← atual" : ms_name[m]
            printf "| %s | `%s` %d%% | %d de %d |\n", label, bar(pct[m]), pct[m], done[m], total[m]
        }

        for (m = 1; m <= n_ms; m++) {
            print ""
            printf "## %s · %d%%\n\n", ms_name[m], pct[m]
            if (ms_name[m] ~ /^M(0[789]|1[0-6]) /) {
                printf "Subtarefas marcadas: %d de %d (%d%%).\n\n", sub_done[m], sub_total[m], sub_total[m] ? int(100 * sub_done[m] / sub_total[m] + 0.5) : 0
                print "[ADR 092](docs/decisions/decisoes.md#adr-092--compatibilidade-e-otimização-por-coorte) · Otimizações e compatibilidade por [coorte](docs/roadmap/coortes-pos-m06.md). Acompanhar o contrato e a validação de cada [sucessora da AET-169](docs/roadmap/decomposicao-169.md)."
                print ""
            }
            if (ms_name[m] ~ /^M07 /) {
                print "O encerramento do M07 exige as tarefas e validações do marco e pelo menos [14 aplicativos distintos com Perfect no QuickCore](docs/roadmap/coortes-pos-m06.md#m07--instalação-e-navegação-local)."
                print ""
            }
            print "| Tarefa | Estado | Dependências ainda abertas |"
            print "| --- | --- | --- |"
            k = split(ms_tasks[m], t, " ")
            for (i = 1; i <= k; i++) {
                id = t[i]
                open_deps = ""
                if (!closed(id)) {
                    nd = split(deps[id], d, " ")
                    for (j = 1; j <= nd; j++)
                        if (!closed(d[j]))
                            open_deps = open_deps (open_deps == "" ? "" : ", ") "[" d[j] "](tasks/" file[d[j]] ")"
                }
                if (open_deps == "") open_deps = "—"
                label = state[id]
                gsub(/\]\(evidencias\//, "](tasks/evidencias/", label)
                if (label ~ /\]\([0-9][0-9][0-9]-/) sub(/\]\(/, "](tasks/", label)
                if (ms_name[m] ~ /^M(0[789]|1[0-6]) /) {
                    subtasks(id)
                    if (sub_count) label = label " · " sub_checked "/" sub_count " subtarefas"
                }
                if (ms_name[m] ~ /^M06 /) {
                    path = dir file[id]
                    count = 0
                    checked = 0
                    while ((getline line < path) > 0) {
                        if (line ~ /^- \[[xX ]\] /) count++
                        if (line ~ /^- \[[xX]\] /) checked++
                    }
                    close(path)
                    sub(/ · [0-9]+\/[0-9]+ critérios$/, "", label)
                    if (count) label = label " · " checked "/" count " critérios"
                }
                printf "| [%s](tasks/%s) · %s | %s | %s |\n", id, file[id], title[id], label, open_deps
            }
        }
    }
    ' "$board" "$roadmap"
}

case "${1:-}" in
    --check)
        generate | cmp -s - "$target" || {
            echo "MARCOS.md desatualizado: rode tasks/marcos.sh" >&2
            exit 1
        }
        ;;
    "")
        generate > "$target"
        echo "MARCOS.md atualizado"
        ;;
    *)
        echo "uso: $0 [--check]" >&2
        exit 2
        ;;
esac
