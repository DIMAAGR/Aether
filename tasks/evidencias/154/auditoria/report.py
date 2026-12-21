"""Static portfolio metrics. All ordering comes from the unchanged roadmap."""

import csv
import gzip
import json
import re
import zipfile
from collections import Counter
from pathlib import Path as P

from summarize import compact

root = P(__file__).resolve().parent
rows = json.loads(P("index.json").read_text())
original = list(range(1, 101))
routes = (root / "rotas.txt").read_text().splitlines()
rules = [s.split("\t") for s in (root / "capacidades.tsv").read_text().splitlines()]
switch = {
    int(n): (int(k), why)
    for n, k, why in (
        s.split("\t") for s in (root / "propostas.tsv").read_text().splitlines()
    )
}
proposal = [switch.get(n, (n, ""))[0] for n in original]
assert len(set(proposal)) == len(routes) == 100


def join(s):
    return " · ".join(sorted(set(s)))


def method(m):
    return compact(m).rsplit(".", 2)[-2] + "." + compact(m).split(".")[-1]


def mark(n):
    return f"M{7 + (n - 1) // 10:02}" if n <= 100 else "Reserva"


def block(reason):
    tags = []
    for needle, key in [
        ("processo além", "Multiprocesso"),
        ("16 KiB", "16 KiB"),
        ("zip: limite", "Limite ZIP"),
        ("somente v1", "Somente v1"),
        ("PT_INTERP", "PT_INTERP"),
        ("segmento termina", "Segmento ELF"),
        ("namespace", "Namespace"),
        ("launcher MAIN", "Sem launcher"),
    ]:
        if needle in reason:
            tags.append(key)
    return join(tags) or (
        "OK" if reason == "OK" else "Perfil ELF" if "[elf]" in reason else "Outro"
    )


prior_api = set()
prior_native = set()
data = {}
evidence = P("proof")
for key, meta in rows.items():
    n = int(key)
    r = json.loads(gzip.decompress((evidence / (key + ".json.gz")).read_bytes()))
    assert r["meta"]["hash"] == meta["hash"]
    gate = json.loads((evidence / (key + ".pre")).read_text())
    links = r["links"]
    chains = {
        method(t[-1]): " → ".join(map(method, t))
        for paths in links.values()
        for t in paths
    }
    ops = sorted(chains)
    methods = [m for m in r["methods"] if not m.startswith("Landroid/support/")]
    calls = sorted(set(map(compact, methods)))
    text = "\n".join(calls)
    caps = {}
    services = set()
    for title, owner, rule in rules:
        hit = re.search(r"^.*?(?:" + rule + r").*$", text, re.MULTILINE)
        if hit:
            caps[title] = hit[0]
            services.add(owner)
    native = r["elf"]
    deps = sorted({x for e in native.values() for x in e.get("needed", [])})
    risk = sorted(k for k, e in native.items() if not e.get("load16k"))
    libs = sorted(r["frameworks"])
    native_names = set(native)
    delta_api = len(set(methods) - prior_api)
    delta_native = sorted(native_names - prior_native)
    if n <= 100:
        prior_api.update(methods)
        prior_native.update(native_names)
    data[n] = {
        "delta_api": delta_api,
        "delta_native": delta_native,
        "n": n,
        "name": meta["name"],
        "id": meta["package"],
        "source": meta["source"],
        "version": meta["versionName"],
        "vc": meta["versionCode"],
        "size": round(meta["size"] / 1e6, 2),
        "sha": meta["hash"],
        "sdk": str(meta["minSdkVersion"]) + " → " + str(meta["targetSdkVersion"]),
        "stage": mark(n),
        "route": meta["route"],
        "note": routes[n - 1] if n <= 100 else "",
        "libs": libs,
        "api": caps,
        "owners": sorted(services),
        "iface": sorted({x.split(".")[0] for x in ops}),
        "ops": ops,
        "chains": chains,
        "elf": sorted(native),
        "deps": deps,
        "risk": risk,
        "gate": block(gate["reason"]),
        "details": gate["reason"][:620],
        "passed": gate["exit"] == 0,
        "signals": sorted(set(caps) | {"Lib · " + l for l in libs}),
        "methods": len(methods),
        "direct": sum(1 for m in calls if m.endswith(".transact")),
        "intent": sorted(s for s in r["manifest"] if ".intent.action." in s),
        "perm": sorted(a[0] for a in meta["uses-permission"] or []),
    }


def union(seq, field="ops"):
    return set().union(*(data[i][field] for i in seq))


def ok(seq):
    return [i for i in seq if data[i]["passed"]]


def jac(i, j):
    a = set(data[i]["ops"])
    b = set(data[j]["ops"])
    return len(a & b) / len(a | b) if a | b else 0


def evaluate(seq):
    freq = Counter(op for i in seq for op in data[i]["ops"])
    sm = Counter(x for i in seq for x in data[i]["signals"])
    acc = set()
    tested = set()
    sig = set()
    table = {}
    for idx, n in enumerate(seq):
        r = data[n]
        ops = set(r["ops"])
        signals = set(r["signals"])
        new = ops - acc
        near = max(seq[:idx], key=lambda prev: jac(n, prev), default=None)
        table[n] = {
            "new": sorted(new),
            "sim": round(jac(n, near) * 100, 1) if near else 0,
            "near": near,
            "unique": sorted(o for o in ops if freq[o] == 1),
            "fresh": sorted(signals - sig),
            "shared": sorted(o for o in new if freq[o] >= 10),
            "ready": sorted(ops - tested) if r["passed"] else [],
            "reach": sum(1 for j in seq[idx + 1 :] if new.intersection(data[j]["ops"])),
            "distinct": sorted(s for s in signals if sm[s] == 1),
        }
        acc |= ops
        sig |= signals
        if r["passed"]:
            tested |= ops
    return table


base = evaluate(original)
sim = evaluate(proposal)
for i, r in data.items():
    if i in base:
        r.update(base[i])
    else:
        closest = max(original, key=lambda j: jac(i, j))
        r.update(
            new=sorted(set(r["ops"]) - union(original)),
            fresh=sorted(set(r["signals"]) - union(original, "signals")),
            near=closest,
            sim=round(100 * jac(i, closest), 1),
            unique=[],
            shared=[],
            ready=[],
            reach=0,
            distinct=[],
        )
for seq in [original, proposal]:
    print(
        "N / OK / Binder / Binder OK / sinais / sinais OK",
        len(seq),
        len(ok(seq)),
        len(union(seq)),
        len(union(ok(seq))),
        len(union(seq, "signals")),
        len(union(ok(seq), "signals")),
    )
print(
    "Lost signals",
    union(original, "signals") - union(proposal, "signals"),
    "new",
    union(proposal, "signals") - union(original, "signals"),
)
print(
    "Lost Binder",
    union(original) - union(proposal),
    union(ok(original)) - union(ok(proposal)),
)
print(
    "Zero",
    sum(not data[i]["new"] for i in original),
    "risk",
    sum(len(data[i]["risk"]) for i in original),
)
print("common", Counter(x for i in original for x in data[i]["api"]).most_common(17))
for start in range(0, 100, 10):
    group = original[start : start + 10]
    alt = proposal[start : start + 10]
    best = max(ok(group), key=lambda i: (len(data[i]["shared"]), len(data[i]["ready"])))
    print(
        mark(start + 1),
        len(ok(group)),
        len(ok(alt)),
        sum(len(base[i]["new"]) for i in group),
        sum(len(sim[i]["new"]) for i in alt),
        best,
        len(data[best]["shared"]),
        len(data[best]["ready"]),
    )
print("gates", Counter(data[n]["gate"] for n in original))
for i, (j, _) in switch.items():
    print(
        i,
        j,
        len(data[i]["new"]),
        len(sim[j]["new"]),
        len(set(data[j]["ops"]) - union(original)),
        len(set(data[j]["ops"]) - union(ok(original))),
        len(data[j]["ops"]),
        data[j]["gate"],
    )
print(
    "Top share",
    [
        (i, len(base[i]["shared"]), base[i]["reach"])
        for i in sorted(original, key=lambda i: -len(base[i]["shared"]))[:9]
    ],
)
print(
    "frequencies",
    [
        (name, sum(name in data[n]["api"] for n in original))
        for name in [
            "IME cliente",
            "Área de transferência",
            "Alarme",
            "Notificação",
            "WebView",
            "Localização",
            "Foco de áudio",
            "Vínculo de serviço",
            "Vídeo",
            "Widgets",
            "Bluetooth LE",
            "SQLite local",
            "GNSS",
            "Preenchimento",
            "Síntese de fala",
            "Acesso a documentos",
            "MIDI",
        ]
    ],
)
print(
    "total", len(data), len(ok(list(data))), sum(len(data[n]["elf"]) for n in original)
)
dest = P("entrega")
dest.mkdir(exist_ok=True)
with (dest / "matriz.csv").open("w", encoding="utf-8-sig", newline="") as f:
    w = csv.writer(f, delimiter=";")
    w.writerow(
        [
            "N",
            "Marco",
            "Aplicativo",
            "Pacote",
            "Versão",
            "Código",
            "SDK mín → alvo",
            "Preflight",
            "Motivo",
            "Jornada",
            "Controle",
            "Frameworks e bibliotecas",
            "Capacidades",
            "APIs de exemplo",
            "Serviços e donos candidatos",
            "Interfaces Binder",
            "Operações Binder",
            "Δ métodos",
            "Δ bibliotecas ARM64",
            "Nº Binder",
            "Δ Binder",
            "Novas operações",
            "Δ elegível",
            "Exclusivas",
            "Novos sinais",
            "Anterior mais próximo",
            "Jaccard %",
            "ELF ARM64",
            "DT_NEEDED",
            "Risco 16 KiB",
            "Permissões declaradas",
            "SHA-256",
            "Fonte",
        ]
    )
    for n, r in sorted(data.items()):
        w.writerow(
            [
                n,
                r["stage"],
                r["name"],
                r["id"],
                r["version"],
                r["vc"],
                r["sdk"],
                r["gate"],
                r["details"],
                r["route"],
                r["note"],
                join(r["libs"]),
                join(r["api"]),
                join(r["api"].values()),
                join(r["owners"]),
                join(r["iface"]),
                join(r["ops"]),
                r["delta_api"],
                join(r["delta_native"]),
                len(r["ops"]),
                len(r["new"]),
                join(r["new"]),
                len(r["ready"]) if n <= 100 and r["passed"] else "—",
                join(r["unique"]),
                join(r["fresh"]),
                r["near"],
                r["sim"],
                join(r["elf"]),
                join(r["deps"]),
                join(r["risk"]),
                join(r["perm"]),
                r["sha"],
                r["source"],
            ]
        )
with (dest / "operacoes.csv").open("w", encoding="utf-8-sig", newline="") as f:
    w = csv.writer(f, delimiter=";")
    w.writerow(
        [
            "Operação",
            "APKs originais",
            "Com preflight OK",
            "IDs originais",
            "IDs propostos",
            "Alternativas",
        ]
    )
    for op in sorted(union(data)):

        def ids(seq, operation=op):
            return [i for i in seq if operation in data[i]["ops"]]

        w.writerow(
            [
                op,
                len(ids(original)),
                len(ids(ok(original))),
                *(
                    " ".join(map(str, ids(t)))
                    for t in [original, proposal, sorted(set(data) - set(original))]
                ),
            ]
        )
main = {6, 31, 35, 55, 68, 84}
pilot = [proposal[n - 1] if n in main else n for n in original]
for test in (pilot, proposal):
    assert len(set(test)) == 100
    assert not union(original) - union(test)
    assert not union(ok(original)) - union(ok(test))
    assert set(test) - set(original) <= set(ok(list(data)))
    print(
        "CHECK",
        len(ok(test)),
        len(union(test)),
        len(union(ok(test))),
        len(union(test, "signals")),
    )
# Use the approved operation scripts in the live view, keeping the historical ones intact.
approved_routes = {}
for line in (root.parents[3] / "docs/roadmap/coortes-pos-m06.md").read_text().splitlines():
    if re.match(r"^\| \d+ \|", line):
        columns = line.split("|")
        approved_routes[int(columns[1])] = columns[-2].strip()
bundle = {
    "approved": approved_routes,
    "rows": list(data.values()),
    "changes": switch,
    "scenario": sim,
    "main": sorted(main),
}
(dest / "data.json").write_text(
    json.dumps(bundle, ensure_ascii=False, separators=(",", ":"))
)

template = (root / "painel.html").read_text()
(dest / "auditoria.html").write_text(
    template.replace(
        "/*DADOS*/", (dest / "data.json").read_text().replace("<", r"\u003c")
    )
)
with (dest / "matriz-resumo.tsv").open("w", encoding="utf8", newline="") as fp:
    w = csv.writer(fp, delimiter="\t", lineterminator="\n")
    w.writerow(
        [
            "N",
            "Marco",
            "App",
            "ID",
            "versionCode",
            "Preflight",
            "Binder",
            "Δ Binder",
            "Δ elegível",
            "Exclusivas",
            "Mais próximo",
            "Jaccard %",
            "Δ assinaturas DEX",
            "ELF ARM64",
            "Risco 16 KiB",
            "Frameworks e bibliotecas",
            "Serviços e componentes candidatos",
            "Capacidades",
            "Operações novas",
            "Percurso e controle",
            "SHA-256",
        ]
    )
    for n, r in data.items():
        w.writerow(
            [
                n,
                r["stage"],
                r["name"],
                r["id"],
                r["vc"],
                r["gate"],
                len(r["ops"]),
                len(r["new"]),
                len(r["ready"]) if r["passed"] and n <= 100 else "—",
                len(r["unique"]) if n <= 100 else "—",
                r["near"] or "—",
                r["sim"],
                r["delta_api"],
                len(r["elf"]),
                len(r["risk"]),
                join(r["libs"]),
                join(r["owners"]),
                join(r["api"]),
                join(r["new"]),
                r["note"],
                r["sha"],
            ]
        )
with zipfile.ZipFile(
    dest / "evidencias.zip", "w", compression=zipfile.ZIP_DEFLATED, compresslevel=6
) as archive:
    for i in data:
        r = json.loads(gzip.decompress((evidence / f"{i}.json.gz").read_bytes()))
        r["preflight"] = json.loads((evidence / f"{i}.pre").read_text())
        archive.writestr(
            f"apk/{i:03d}.json", json.dumps(r, ensure_ascii=False, indent=1)
        )
    for name in ["matriz.csv", "operacoes.csv", "auditoria.html"]:
        archive.write(dest / name, name)
    for file in sorted(root.iterdir()):
        if file.is_file() and file.name != "matriz-resumo.tsv":
            archive.write(file, "metodo/" + file.name)
