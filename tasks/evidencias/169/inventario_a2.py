#!/usr/bin/env python3
"""AET-169 A2: one row per class with what the r1 source says it owns.

Usage: inventario_a2.py SOURCES_TREE A4_TSV Q1_TSV DOMINIOS_TSV OUT_TSV

SOURCES_TREE is the same tree as dependencias_a4.py (r1 services, apex and
the 15 Mainline services). Columns added to Q1, A3 and A4:

- responsabilidade: first sentence of the class Javadoc, as upstream wrote it;
- binder_publica / local_publica: the Binder names and local interfaces the
  class publishes (its public and internal contracts);
- estado_persistente: files it keeps (AtomicFile, XML, data/system paths);
- permissoes: android.Manifest.permission names it enforces or checks;
- threads: ServiceThread / HandlerThread names it creates (to match the
  per-thread CPU of AET-168);
- fases_boot: the onBootPhase / onStart / onUser* hooks it overrides;
- encerramento: shutdown hooks (shutdown(), onShutdown, ACTION_SHUTDOWN);
- dominio, autoridade_aether, macos: joined from dominios-a9.tsv (A9).

Source reading by patterns. Every row stays a candidate until a differential
case confirms it.
"""
import re, sys
from pathlib import Path

JAVADOC = re.compile(r'/\*\*(.*?)\*/\s*(?:@[\w.]+(?:\([^)]*\))?\s*)*(?:public\s+|final\s+|abstract\s+)*(?:class|object)\s+(\w+)', re.S)
LOCAL_PUT = re.compile(r'(?:LocalServices\.addService|publishLocalService)\(\s*([A-Za-z0-9_.]+)\.class')
BINDER_PUT = re.compile(r'(?:publishBinderService|ServiceManager\.addService)\(\s*(Context\.[A-Z_]+|"[^"]+"|[A-Z][A-Z0-9_]*)\s*[,)]')
STATE = re.compile(r'new AtomicFile\(\s*new File\([^;]*?"([^"]+)"|new File\([^;]*?"([\w.-]+\.(?:xml|json|bin|db|pb|txt|list))"|"(/data/(?:system|misc)[^"]*)"')
PERM = re.compile(r'(?:Manifest\.permission|android\.Manifest\.permission)\.([A-Z_]+)')
THREAD = re.compile(r'new (?:ServiceThread|HandlerThread)\(\s*"?([\w.$ -]+?)"?\s*[,)]')
HOOKS = re.compile(r'public void (onBootPhase|onStart|onUserStarting|onUserUnlocking|onUserUnlocked|onUserStopping|onUserStopped|onUserSwitching)\(')
SHUTDOWN = re.compile(r'void shutdown\(|onShutdown\(|ACTION_SHUTDOWN')


def binder_names(src):
    # Only Java qualifiers are removable. Dots inside a literal are part of the name.
    return sorted({x[1:-1] if x.startswith('"') else x.removeprefix("Context.")
                   for x in BINDER_PUT.findall(src)})


def sentence(doc):
    text = " ".join(l.strip().lstrip("*").strip() for l in doc.splitlines())
    text = re.sub(r"\{@\w+\s+([^}]*)\}", r"\1", text)
    text = re.sub(r"<[^>]+>", "", text).strip()
    text = text.split(" @")[0]
    cut = re.search(r"(?<=[a-z0-9)])\.\s", text + " ")
    return (text[:cut.end()].strip() if cut else text)[:220].replace("\t", " ") or "-"


def main():
    tree, a4, q1, dom, out = map(Path, sys.argv[1:6])
    domain = {}
    for line in dom.read_text().splitlines():
        if not line.startswith("#"):
            d, aether, macos, names = line.split("\t")
            for n in names.split():
                domain[n] = (d, aether, macos)
    files = {}
    for p in list(tree.rglob("*.java")) + list(tree.rglob("*.kt")):
        if not any(x in str(p) for x in ("/tests/", "/robotests/", "/fakes/")):
            files[p] = None
    q1_rows = {l.split("\t")[0]: l.split("\t") for l in q1.read_text().splitlines()[1:]}
    a4_lines = a4.read_text().splitlines()
    head = a4_lines[0].split("\t")
    extra = ["responsabilidade", "binder_publica", "local_publica", "estado_persistente", "permissoes",
             "threads", "fases_boot", "encerramento", "operacoes_q1", "boot_fases_ms_q1",
             "dominio", "autoridade_aether", "macos"]
    rows = []
    for line in a4_lines[1:]:
        r = line.split("\t")
        fqn = r[0]
        rel = fqn.replace(".", "/")
        own = [p for p in files if str(p).endswith(("/" + rel + ".java", "/" + rel + ".kt"))]
        if not own:
            rows.append(r + ["-"] * 8 + q1_rows[fqn][3:5] + list(domain[fqn.split(".")[-1]]))
            continue
        base = own[0]
        group = [base] + sorted(q for q in base.parent.glob(base.stem + "*" + base.suffix) if q != base and q in files)
        src = "\n".join(q.read_text(errors="replace") for q in group)
        main_src = base.read_text(errors="replace")
        doc = "-"
        for m in JAVADOC.finditer(main_src):
            if m.group(2) == base.stem:
                doc = sentence(m.group(1))
                break
        state = sorted({next(x for x in g if x) for g in STATE.findall(src)})
        rows.append(r + [
            doc,
            ";".join(binder_names(src)) or "-",
            ";".join(sorted({x.split(".")[-1] for x in LOCAL_PUT.findall(src)})) or "-",
            ";".join(state[:8]) + (f";+{len(state) - 8}" if len(state) > 8 else "") or "-",
            str(len(set(PERM.findall(src)))),
            ";".join(sorted(set(THREAD.findall(src)))) or "-",
            ";".join(sorted(set(HOOKS.findall(src)))) or "-",
            "sim" if SHUTDOWN.search(src) else "-",
            *q1_rows[fqn][3:5],
            *domain[fqn.split(".")[-1]],
        ])
    out.write_text("\n".join(["\t".join(head + extra)] + ["\t".join(r) for r in rows]) + "\n")
    print(f"{len(rows)} linhas; sem Javadoc: {sum(r[len(head)] == '-' for r in rows)}; "
          f"com estado persistente: {sum(r[len(head) + 3] != '-' for r in rows)}; "
          f"com threads próprias: {sum(r[len(head) + 5] != '-' for r in rows)}")


if __name__ == "__main__":
    main()
