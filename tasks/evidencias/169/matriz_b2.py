#!/usr/bin/env python3
"""AET-169 B2: matriz de responsabilidades do regime QuickCore.

Junta, por classe das 146 do inventário:
  - A2 (responsabilidades-a2.tsv): destino Q1, domínio, nomes Binder publicados;
  - A6 (contratos-a6.tsv): constante de contexto -> nome, citações nos APKs externos;
  - baseline do build 55: primeiros despachos Binder de processos de app
    (linhas `binder-first ... role=app name=N code=C` do authority.stderr das aberturas).

Classe de responsabilidade (rótulos da tarefa; a primeira regra que vale):
  fundamental do QuickCore        domínio do núcleo (processos, apps, permissões) com nome usado por app;
  já exercida por autoridade do Aether  destino Q1 já é autoridade ou fronteira do Aether;
  contrato Android com fachada de compatibilidade  nome usado por app fora do núcleo;
  do hospedeiro                   destino Q1 hospedeiro sem uso observado nem citado;
  legitimamente indisponível      destino Q1 omissão sem uso;
  sob demanda                     publica nome Binder sem uso observado nem citado;
  infraestrutura interna dispensável do SystemServer  sem nome Binder publicado;
  exige investigação              sobra do Q1 sem nome usado.
OVERRIDES registra as exceções decididas à mão, com o motivo na coluna nota.

Tipo de dependência (os quatro da tarefa): 1 necessária aos apps (nome observado ou citado);
2 necessária aos contratos fundamentais (domínio do núcleo); 3 existe só pelo SystemServer
original (interna, com dependentes fora do núcleo ou nenhum); 4 desaparece quando outra
responsabilidade passa ao QuickCore (interna, e todos os dependentes iniciados são do núcleo).

Uso: matriz_b2.py BASELINE_BATCH [Context.java r1] > matriz-b2.tsv
Context.java resolve constantes ocultas que o SystemServiceRegistry não registra
(ex.: NETWORKMANAGEMENT_SERVICE -> network_management).
"""
import csv
import glob
import os
import re
import sys
from collections import defaultdict

HERE = os.path.dirname(os.path.abspath(__file__))
CORE = {"processos_ciclo", "gerenciamento_apps", "permissoes_identidade"}
LINE = re.compile(r"binder-first .*role=(\S+) name=(\S+) code=(\d+)")
# Papéis de processos do sistema; os demais são o rótulo do pacote do app (ex.: `dev`).
SYSTEM_ROLES = {"system_server", "shell", "surfaceflinger", "servicemanager", "zygote", "native"}
# Nomes que SystemServer.java publica direto (ServiceManager.addService) para classes do inventário.
PUBLISHED_FOR = {"window": "com.android.server.wm.WindowManagerService",
                 "input": "com.android.server.input.InputManagerService"}
OVERRIDES = {
    "com.android.server.SystemServer": (
        "infraestrutura interna dispensável do SystemServer", "-",
        "o processo inteiro; os nomes que publica direto têm linhas SystemServer.java:<nome>"),
    "com.android.server.SystemService": (
        "infraestrutura interna dispensável do SystemServer", "-",
        "classe abstrata (A3); o ciclo de vida passa ao QGK"),
    "com.android.server.pm.PackageInstallerService": (
        "já exercida por autoridade do Aether", "admissão do catálogo assinado + installd",
        "a instalação vem do catálogo; IPackageInstaller chega por package e responde como "
        "instalação recusada por política"),
    "com.android.server.pm.StagingManager": (
        "infraestrutura interna dispensável do SystemServer", "-",
        "instalação em estágio de APEX; o Store do Aether fixa os APEX"),
    "com.android.server.policy.PermissionPolicyService": (
        "exige investigação", "-",
        "sincroniza permissões em tempo de execução com AppOps; depende da questão aberta da A5"),
}
OVERRIDES["com.android.server.content.ContentService"] = (
    "exige investigação", "-",
    "observadores e notifyChange de settings; decisão junto do SettingsProvider "
    "(docs/architecture/quickcore.md, seção 7)")
# Dono no ambiente das responsabilidades fundamentais: a semântica fica no subsistema,
# o QuickCore (core/app) só compõe e supervisiona (quickcore.md, seção 2).
CORE_OWNER = {
    "processos_ciclo": "autoridade de atividades (subsystems/android/activity)",
    "gerenciamento_apps": "autoridade de pacotes (subsystems/android/package)",
    "permissoes_identidade": "autoridade de permissões ou de usuários (subsystems/android)",
}
OVERRIDES["com.android.server.alarm.AlarmManagerService"] = (
    "fundamental do QuickCore", "autoridade de alarmes (subsystems/android; relógio do hospedeiro)",
    "usada por apps; não é semântica de Activity, por isso dono próprio")
# Usados pelo framework do processo do app sem getSystemService (ContentResolver),
# por isso ausentes de A6 e de binder-first por nome de serviço.
APP_FRAMEWORK = {"com.android.server.content.ContentService",
                 "com.android.providers.settings.SettingsProvider"}
# Responsabilidades fora do services.jar que o regime QuickCore precisa atender.
EXTRA = [("com.android.providers.settings.SettingsProvider", "conteudo_dados", "settings",
          "exige investigação",
          "roda dentro do system_server (UID 1000); autoridade Rust ou processo ART próprio "
          "(quickcore.md, seção 7)")]
APKS = ["calculator-10-foss-release.apk", "aosp-music.apk", "desk-clock-1-8.apk",
        "uptodown-org.fossify.musicplayer.apk", "F-Droid.apk"]


def read(name):
    with open(os.path.join(HERE, name), newline="") as fh:
        rows = [l for l in fh if not l.startswith("# ")]
    return list(csv.DictReader(rows, delimiter="\t"))


def observed(batch):
    seen = defaultdict(lambda: defaultdict(set))  # name -> code -> launches
    launches = sorted(glob.glob(os.path.join(batch, "launch-*")))
    for launch in launches:
        for err in glob.glob(os.path.join(launch, "activity-*", "authority.stderr")):
            with open(err, errors="replace") as fh:
                for line in fh:
                    m = LINE.search(line)
                    if m and m.group(1) not in SYSTEM_ROLES:
                        seen[m.group(2)][int(m.group(3))].add(os.path.basename(launch))
    return seen, len(launches)


def main():
    batch = sys.argv[1]
    seen, n = observed(batch)
    a6 = read("contratos-a6.tsv")
    const = {}
    if len(sys.argv) > 2:
        with open(sys.argv[2]) as fh:
            src = fh.read()
        const.update(re.findall(r'public static final String (\w+_SERVICE\w*) = "([^"]+)";', src))
        const.update(re.findall(r'public static final String (COUNTRY_DETECTOR) = "([^"]+)";', src))
    const.update({r["contexto"]: r["nome"] for r in a6})
    cited = {r["nome"]: [a for a in APKS if r.get(a) == "sim"] for r in a6}
    out = csv.writer(sys.stdout, delimiter="\t", lineterminator="\n")
    out.writerow(["# AET-169 B2: papel de cada classe no regime QuickCore; "
                  f"observado = primeiros despachos de app em {n} aberturas da baseline b55"])
    out.writerow(["component", "dominio", "iniciado_b55", "destino_q1", "nomes_binder",
                  "observado_app", "citado_apks", "classe_responsabilidade", "tipo_dependencia",
                  "dono_quickcore", "autoridade_do_dominio", "nota"])
    roles = defaultdict(int)
    rows = read("responsabilidades-a2.tsv")
    ss = "com.android.server.SystemServer"
    published = {}
    for r in rows:
        published[r["component"]] = [const.get(b, b) for b in r["binder_publica"].split(";")
                                     if b and b != "-"]
    dom_of = {r["component"].split(".")[-1]: r["dominio"] for r in rows}
    direct = published.pop(ss)
    for nm in direct:
        if nm in PUBLISHED_FOR:
            published[PUBLISHED_FOR[nm]].append(nm)
    published[ss] = []
    blank = {"dominio": "-", "iniciado_b55": "sim", "destino_q1": "-", "autoridade_aether": "-",
             "macos": "-"}
    for nm in direct:
        if nm not in PUBLISHED_FOR:
            comp = f"SystemServer.java:{nm}"
            published[comp] = [nm]
            rows.append(dict(blank, component=comp))
    for comp, dom, nm, role, note in EXTRA:
        published[comp] = [nm]
        rows.append(dict(blank, component=comp, dominio=dom))
        OVERRIDES[comp] = (role, "-", note)
    for r in rows:
        names = published[r["component"]]
        obs = []
        for nm in names:
            for code, ls in sorted(seen.get(nm, {}).items()):
                obs.append(f"{nm}:{code}({len(ls)}/{n})")
        cit = sorted({a.split("-")[0].split(".")[0] for nm in names for a in cited.get(nm, [])})
        used = bool(obs or cit) or r["component"] in APP_FRAMEWORK
        q1 = r["destino_q1"]
        dom = r["dominio"]
        note = "-"
        if r["component"] in OVERRIDES:
            role, owner, note = OVERRIDES[r["component"]]
        elif dom in CORE and used:
            role, owner = "fundamental do QuickCore", CORE_OWNER[dom]
        elif q1.startswith("Aether"):
            role, owner = "já exercida por autoridade do Aether", r["autoridade_aether"]
        elif used:
            role, owner = "contrato Android com fachada de compatibilidade", "a definir no B5"
        elif q1 == "hospedeiro":
            role, owner = "do hospedeiro", r["macos"]
        elif q1 == "omissão por contrato":
            role, owner = "legitimamente indisponível", "-"
        elif names:
            role, owner = "sob demanda", "a definir no B5"
        elif q1.startswith("a decidir"):
            role, owner = "exige investigação", "-"
        else:
            role, owner = "infraestrutura interna dispensável do SystemServer", "-"
        deps = [d for d in r.get("dependentes_iniciados", "-").split(";") if d and d != "-"]
        if used:
            kind = "1"
        elif dom in CORE:
            kind = "2"
        elif not names and deps and all(dom_of.get(d) in CORE for d in deps):
            kind = "4"
        elif not names:
            kind = "3"
        else:
            kind = "-"
        roles[role] += 1
        out.writerow([r["component"], dom, r["iniciado_b55"], q1, ";".join(names) or "-",
                      " ".join(obs) or "-", ",".join(cit) or "-", role, kind, owner, r["autoridade_aether"], note])
    print("# " + " · ".join(f"{k} {v}" for k, v in sorted(roles.items(), key=lambda x: -x[1])),
          file=sys.stderr)
    unowned = sorted(set(seen) - {nm for v in published.values() for nm in v})
    print("# nomes observados sem classe publicadora no inventário: " + " ".join(unowned),
          file=sys.stderr)


if __name__ == "__main__":
    main()
