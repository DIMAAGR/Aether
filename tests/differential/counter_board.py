"""Render a portable, offline review from pinned, independently verified cohorts."""
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DOC = ROOT / "docs/research"
E = ROOT / "tasks/evidencias"
BASE = E / "125"
OUT = E / "043/133"
MAC = "../../src/platforms/macos/android_window.swift"
REPORT = "../../tasks/evidencias/"


def rows(path):
    return list(map(json.loads, path.read_text().splitlines()))


def board():
    run, = rows(BASE / "counter-08fe22a14a.jsonl")
    workers, services, spans = [json.loads(p.read_text()) for p in (
        BASE / "workers-08fe22a14a.json", BASE / "consumers-08fe22a14a.json", OUT / "spans.json")]
    if any(x["session"] != run["session"] for x in [workers, services, spans]):
        raise ValueError("mixed sessions")
    clicks = json.loads((E / "043/35ab/clicks.json").read_text())
    ab = rows(OUT / "window.jsonl")
    if [x["mode"] for x in ab] != list("ABBA") or len({x["session"] for x in ab}) != 4:
        raise ValueError("incomplete window experiment")
    pages = []

    def page(title, note, source, label):
        pages.append((title, note, source, label, []))

    def item(title, value, body, width=1, start=0, state="fact", depth=0):
        pages[-1][-1].append((title, value, body, width, start, state, depth))

    page("Processos", "Spawn até coleta pelo supervisor, eixo comum em ms. As barras se sobrepõem. Linhas de session.py em a64bf45.", "auditoria-workers.md", "Responsabilidades")
    descriptions = {}
    for line in (DOC / "auditoria-workers.md").read_text().split("## Inventário por autoridade")[1].splitlines():
        if line.startswith("| "):
            cells = [v.strip() for v in line.strip("|").split("|")]
            if len(cells) == 4:
                descriptions[cells[0]] = " · ".join(cells[1:])
    end = max(w["reap_ns"] for w in workers["workers"])
    for w in sorted(workers["workers"], key=lambda x: x["spawn_ns"]):
        a, b = w["spawn_ns"], w["reap_ns"]
        item(f'{w["name"]} · {w["pid"]}', f'{a/1e6:.1f} → {b/1e6:.1f}', descriptions[w["name"]] +
             f' · saída {w["exit"]}', (b-a)/end, a/end)

    page("CLI → Metal", "Duração de cada trecho em ms, após parsing. Mesma escala. Os intervalos incluem esperas.", "../../src/core/app/activity/visual.rs#L137", "launch_visual_with_logs")
    origin = run["request_to_metal_ms"] - run["ms"]["metal.presented"]
    points = [("Entrada", 0), ("Catálogo", run["catalog_ms"]), ("Chamada do supervisor", origin-run["supervisor_ms"])]
    points += [(k, v+origin) for k, v in run["ms"].items() if v <= run["ms"]["metal.presented"]]
    for (name, left), (target, right) in zip(points, points[1:]):
        item(name+" → "+target, f"{right-left:.3f}", f"Acumulado {right:.3f} ms", (right-left)/run["request_to_metal_ms"])

    page("Tempo acumulado", "Marcos do supervisor desde session.prepare até retirada da prontidão. Unidade em ms.", REPORT+"125/counter-08fe22a14a.jsonl", "Traço")
    marks = dict(services["host_ms"], **run["ms"])
    for k, v in sorted(marks.items(), key=lambda kv: kv[1]):
        item(k, f"{v:.3f}", "Relógio do host · 08fe22a14a", v/max(marks.values()))

    page("Dependências", "Adjacências estáticas DEX r1. Barras por número de destinos. Clique para ver as arestas. Referência estática não prova uso.", REPORT+"125/services-r1.jsonl", "Grafo DEX")
    graph = rows(BASE / "services-r1.jsonl")
    observed = {s["name"]: s for s in services["services"]}
    if len(graph) != 146 or sum(len(s["dependencies"]) for s in graph) != 223:
        raise ValueError("review DEX generation")
    max_degree = max(len(s["dependencies"]) for s in graph)
    for node in sorted(graph, key=lambda x: -len(x["dependencies"])):
        name = node["name"]
        seen = observed.get(name)
        deps = list(node["dependencies"])
        item(name.split(".")[-1], str(len(deps)), f'{node["jar"]} · {name}\n' +
             (f'managed.stderr L{seen["first_line"]} · {seen["classification"]}' if seen else "Sem correspondência nominal") +
             "".join("\n↳ "+d for d in deps), len(deps)/max_degree, state="fact" if seen else "gap")

    page("Thread principal", "Árvore dos intervalos positivos observados, ordem de abertura. Inclusivo / residual em ms. Residual inclui esperas e filhos não instrumentados. Lacunas em cinza.", REPORT+"043/133/spans.json", "Intervalos")
    scale = max(r[1] for r in spans["spans"])
    parents = {}
    for name, duration, residual, depth in spans["spans"]:
        parents[depth] = name
        item(name, f'{duration} / {residual if residual is not None else "?"}', " → ".join(parents.get(d, "?") for d in range(depth+1)),
             duration/scale, state="fact" if residual is not None else "gap", depth=depth)
    for gap in spans["gaps"]:
        item(gap[1], "?", str(gap), state="gap")

    page("Identidade", "Efeitos distintos por geração. A pilha WMS → finishBooting → maybeUnlockUser ainda existe. O relógio registra a observação.", "auditoria-servicos.md", "Pilha e limites")
    for k, v in services["host_ms"].items():
        if k.startswith(("user.", "core.", "storage.", "environment.", "activity.", "package.")):
            item(k, f"{v:.3f} ms", "Desde session.prepare · ver activation.jsonl", v/max(marks.values()))
    item("Keystore · índice WAL", "EBADF", "managed.stderr L5822–5824 · autorização de recuperação ainda sem prova", state="gap")

    page("Binder", "Origem → oferta · PID proprietário. Número de primeiras chaves por oferta. Não mede o volume de transações.", REPORT+"125/consumers-08fe22a14a.json", "Consumidores")
    scale = max(len(o["first"]) for o in services["offers"])
    for o in sorted(services["offers"], key=lambda x: -len(x["first"])):
        calls = o["first"]
        item(f'{o["name"]} · {o["owner_pid"]}', str(len(calls)), o["classification"] +
             "".join(f'\n{c["role"]} ({c["sender_pid"]}) → {o["name"]} · código {c["code"]} · +{c["delay_us"]} µs desde oferta' for c in calls),
             len(calls)/scale, state="fact" if calls else "gap")

    page("Apresentação", "Intervalos aninhados ou concorrentes. Renderer pode sobrepor Canvas. Janela está dentro do primeiro quadro.", MAC+"#L506", "draw")
    for key in ["renderer_prepare_ms", "window_prepare_ms", "first_frame_ms"]:
        item(key, str(run[key])+" ms", "AppKit e Metal · preview.stdout", run[key]/run["first_frame_ms"])
    item("Canvas → fila do produtor", "?", "Sem duração exclusiva", state="gap")

    page("Dois cliques", "Sessão 35ab · UP até a mudança de valor no drawable. OCR posterior. Intervalos de parede em ms.", REPORT+"043/35ab/clicks.json", "Gestos e recibos")
    for c in clicks["clicks"]:
        up, frame = c["up"], c["frame"]
        steps = [("AppKit", up["received_ns"]), ("Coordenadas", up["mapped_ns"]), ("Supervisor", up["relay"]["forwarded_ns"]),
                 ("Quadro alterado", frame["received_ns"]), ("Submit", frame["submit_ns"]), ("Metal", frame["presented_ns"])]
        for (a, x), (b, y) in zip(steps, steps[1:]):
            item(f'{c["id"]} · {a} → {b}', f"{(y-x)/1e6:.4f}", f'Camada {clicks["layer"]} · quadro {frame["id"]} · buffer {clicks["counts"][c["id"]]["buffer"]} · UP → Metal {c["up_to_present_ns"]/1e6:.3f} ms · inclui filas. JNI e listener sem relógio próprio.', (y-x)/c["up_to_present_ns"])

    page("Memória", "Maior footprint observado por PID em MiB. Amostras em instantes distintos, sem soma. Não mede o pico real.", REPORT+"125/workers-08fe22a14a.json", "Amostras")
    for w in workers["workers"]:
        size = (w.get("max_observed") or {}).get("footprint_bytes")
        item(w["name"], f"{size/2**20:.2f}" if size is not None else "?", f'{len(w["samples"])} amostra(s) · PID {w["pid"]}',
             (size or 0)/2**20/run["resources"]["largest_worker_mib"], state="fact" if size is not None else "gap")

    page("QGK", "Proposta por operação. Cada consumidor devolve a concessão. Falha ou revogação impede novas execuções.", "../../tasks/133-correlacao-counter.md", "Dependências")
    for label, text in [("QuickCore → catálogo", "Validar geração, pacote e instalação persistida"),
                        ("Gate IN → Await", "Identidade, armazenamento protegido e autorização independentes da tela"),
                        ("Couple → Execute", "Vincular Activity, janela, display e produtor à sessão"),
                        ("OUT → Free", "Retirar foco e entrada, drenar recibos, revogar descritores e recolher processos")]:
        item(label, "proposta", text, state="plan")

    page("Experimentos", "ABBA · primeiro pacote até apresentação. Sessões distintas do traço público. Comparar os quatro controles antes de atribuir ganho.", REPORT+"043/133/window.jsonl", "Experimento")
    for d in ab:
        item(d["mode"]+" · "+d["session"][9:17], f'{d["first_frame_ms"]} ms',
             f'CLI → Metal {d["request_to_metal_ms"]} ms · janela {d["window_prepare_ms"]} ms · oculta {d["hidden_ms"]} · descartes {d["resources"]["drops"]}', d["first_frame_ms"]/max(x["first_frame_ms"] for x in ab))
    item("B · janela oculta", "hipótese", "Sobrepor construção ao APK. Revalidar foco, geometria e pressão de memória.", state="idea")
    item("Reconciliação IME", "retirada", "Não eliminou inicialização. Ver AET-125.", state="gap")
    java = json.loads((E / "043/35ab/dispatch-a1b6.json").read_text())
    if [c["sha256"] for c in java["counts"]] != [c["sha256"] for c in clicks["counts"]]:
        raise ValueError("Counter output changed")
    page("InputManager", "Sessão a1b6 · intervalos no relógio Java, em ms. Inject inclui espera. Não adicionar ao intervalo da janela.", REPORT+"043/35ab/dispatch-a1b6.json", "Quatro eventos")
    scale = max(max(e["durations_ns"].values()) for e in java["dispatch"])
    for edge in java["dispatch"]:
        phase = "UP" if edge["action"] else "DOWN"
        for name, ns in edge["durations_ns"].items():
            item(f'{edge["id"]} · {phase} · {name}', f'{ns/1e6:.3f}',
                 f'HeadlessServer.visualInput · TID Android {edge["tid"]} · PID alvo {edge["pid"]}', ns/scale)
    profile = json.loads((OUT / "memory-af42.json").read_text())
    page("Repouso", "Sessão af42 · CPU após quatro segundos de apresentação. A coleta adiciona trabalho. Consulte os máximos de footprint por processo.", REPORT+"043/133/memory-af42.json", "Amostragem Darwin")
    scale = max(w.get("steady", {}).get("cpu_ms", 0) for w in profile["memory"].values())
    for role, w in profile["memory"].items():
        interval = w.get("steady")
        body = f'PID {w["pid"]} · máximo amostrado {w["peak_sampled"]["footprint"]/2**20:.1f} MiB'
        if interval:
            item(role, f'{interval["cpu_ms"]:.3f} ms', body +
                 f' · {interval["idle_wakeups"]} idle wakeups em {interval["wall_ns"]/1e9:.3f} s', interval["cpu_ms"]/scale)
        else:
            item(role, "?", body+" · sem par de amostras no período", 0, state="gap")
    # Append to the pinned historical pages. Hash links 1–14 stay stable.
    revision = "c0b375dd"
    activity = "../../src/core/app/activity/visual.rs"
    direct = "../../src/core/app/activity/direct_domain.rs"
    plan = "../../tasks/146-escala.md"
    def flow(title, note, nodes):
        page(title, note, "../../tasks/evidencias/147/plano-dashboard-pos-m06.md", "Revisão e matriz")
        for name, kind, description, source, targets in nodes:
            item(name, {"read": "leitura", "fact": "medição", "idea": "hipótese", "decision": "decisão", "plan": "proposta"}[kind],
                 f"{description}\nRevisão da leitura {revision} · PID/TID/relógio conforme fonte; sem medida própria nesta revisão.\n" +
                 "\n".join("↳ " + target for target in targets), 0, state=kind)
            # Optional eighth field, used only by the appended pages.
            pages[-1][-1][-1] += (source,)

    flow("Fluxo atual · abertura", "Leitura de código em C e medições históricas identificadas; os regimes têm donos diferentes.", [
        ("CLI → admissão", "read", "launch_visual_with_logs e launch · resolver pacote ou APK e reservar instalação", activity+"#L235", ["SystemServer / Hybrid", "QuickCore"]),
        ("Serviços / subgates", "read", "direct_domain::run · composição explícita, projeção e canais; regime.json declara o regime", direct+"#L42", ["Manager", "Allocator", "Activity"]),
        ("Startup frio · recibo", "fact", "Sessão 08fe22a14a, relógio de host e fases no diagrama CLI → Metal. População 1; não reclassificar como quente.", REPORT+"125/counter-08fe22a14a.jsonl", ["Metal"]),
        ("Startup quente", "idea", "Validar a infraestrutura ainda viva antes de classificar uma abertura como quente.", plan, ["Consumidor novo"]),
        ("Segundo app / concorrência", "plan", "AET-146: medir infraestrutura comum e incremento em janelas pareadas, mantendo identidades distintas.", plan, ["App A", "App B"]),
    ])
    flow("Fluxo atual · apresentação e saída", "Medições fixadas de gerações diferentes, e leitura dos componentes que as produzem.", [
        ("Buffers → Metal", "read", "android_window.swift receive / draw / presented. O recibo é separado da conexão visual.", MAC+"#L529", ["Quadro", "Metal"]),
        ("Entrada", "fact", "Sessões 35ab e a1b6: relógios host e Java separados, TID/PID e quadro nas evidências originais.", REPORT+"043/35ab/dispatch-a1b6.json", ["InputManager", "Activity", "Novo quadro"]),
        ("Cópias e GPU", "idea", "Contagens de frames e conclusões GPU não medem bytes copiados ou ocupação GPU; exigir instrumentação do dono.", plan, ["Allocator", "Metal"]),
        ("Processos → retirada", "fact", "Sessão 08fe22a14a: índices de spawn/reap em relógio host; ver página Processos.", REPORT+"125/workers-08fe22a14a.json", ["Preview", "Supervisor", "Retirada"]),
        ("Recuperação", "plan", "AET-146: saída e queda isolada, último consumidor e novo IN; resultado depende da matriz.", plan, ["Revogação", "Novo IN"]),
    ])
    flow("Fluxo proposto · observação", "AET-146 e AET-147: decisões documentadas e propostas de leitura sob demanda, sem estimativas sem fonte.", [
        ("Concessões por geração", "decision", "ADR 083 e AET-146: autoridades existentes para recursos, sem segunda verdade.", "../../docs/decisions/decisoes.md#adr-083--precedência-e-integração-operacional-do-qgk", ["Processos", "Memória", "GPU"]),
        ("Leitura de memória por classe", "plan", "Footprint, RSS, páginas privadas/compartilhadas e memória gráfica com unidade, população e intervalo próprios.", plan, ["Dono de memória", "Allocator"]),
        ("Observação do lote", "plan", "Estado terminal, caso, geração e regime explícito. Ausência permanecente; dados históricos isolados.", "../../tasks/147-painel.md", ["Dashboard", "CLI textual"]),
        ("Comparação", "plan", "Controles frio, quente, segundo app e pressão equivalente com população e relógio definidos. D–G pendentes.", plan, ["Amostras pareadas", "Recuperação"]),
    ])
    return pages


def render():
    pages = board()
    template = (Path(__file__).with_suffix(".html")).read_text()
    payload = json.dumps(pages, ensure_ascii=False, separators=(",", ":")).replace("<", r"\u003c")
    return template.replace("/*DATA*/[]", payload)


if __name__ == "__main__":
    (DOC / "counter_execution_audit.html").write_text(render())
