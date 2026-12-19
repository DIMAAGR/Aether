#!/usr/bin/env python3
"""AET-169 A4: dependencies the static DEX closure does not see.

Usage: dependencias_a4.py SERVICES_TREE Q1_TSV A3_TSV OUT_TSV

SERVICES_TREE is frameworks/base/services of android-15.0.0_r1, extracted from
the gitiles archive (services.tar.gz, sha256 prefix d62ed5cfa53088f2), plus
frameworks/base/apex (apex.tar.gz, bb449ffdfd9725da) and the r1 files of the
15 Mainline services (packages/modules/*), fetched one by one. Source
reading only: this is a map for the differential cases, not a test.

For each of the 146 classes, its own file plus the same-directory files whose
name starts with its simple name (ActivityManagerService*.java and so on):

- local: LocalServices.getService(X.class), resolved to the class that
  publishes X (LocalServices.addService or publishLocalService);
- binder: ServiceManager.getService / getSystemService / waitForService names,
  resolved to the class that publishes them (publishBinderService or
  ServiceManager.addService) when that publisher is in the tree;
- jni: native method declarations;
- broadcast: actions it registers a receiver for;
- callbacks: register*/add* Callback, Listener or Observer calls;
- reflection: Class.forName and getDeclaredMethod/getMethod;
- scheduled: AlarmManager, JobScheduler, delayed handler messages, executors.

The reverse edges answer the A4 question: a class the five operations never
reach (Q1 "sob demanda") is still a startup dependency when a started class
calls it through one of these paths.
"""
import re, sys
from collections import defaultdict
from pathlib import Path

LOCAL_GET = re.compile(r'LocalServices\.getService\(\s*([A-Za-z0-9_.]+)\.class')
LOCAL_PUT = re.compile(r'(?:LocalServices\.addService|publishLocalService)\(\s*([A-Za-z0-9_.]+)\.class')
BINDER_PUT = re.compile(r'(?:publishBinderService|ServiceManager\.addService)\(\s*(Context\.[A-Z_]+|"[^"]+"|[A-Z][A-Z0-9_]*)\s*[,)]')
BINDER_GET = re.compile(r'(?:ServiceManager\.(?:getService|waitForService|checkService|getServiceOrThrow)|getSystemService)\(\s*(Context\.[A-Z_]+|"[^"]+"|[A-Z][A-Z0-9_]*)\s*[,)]')
NATIVE = re.compile(r'\bnative\s+[\w<>\[\], ]+\s+(\w+)\s*\(')
ACTIONS = re.compile(r'(?:new IntentFilter\(|addAction\()\s*((?:Intent|[A-Z]\w*)\.ACTION_[A-Z0-9_]+|"[a-z][\w.]+")')
CALLBACK = re.compile(r'\.(?:register|add)\w*(?:Callback|Listener|Observer)\(')
REFLECT = re.compile(r'Class\.forName\(|\.getDeclaredMethod\(|\.getMethod\(')
SCHEDULE = {
    "alarm": re.compile(r'\bAlarmManager\b.*\b(?:set|setExact|setRepeating|setWindow)\w*\(|mAlarmManager\.set'),
    "job": re.compile(r'JobScheduler\b|\.schedule\(\s*new JobInfo|extends JobService'),
    "delayed": re.compile(r'sendMessageDelayed\(|postDelayed\(|sendEmptyMessageDelayed\('),
    "executor": re.compile(r'Executors\.new\w+\(|ScheduledThreadPoolExecutor|scheduleAtFixedRate|scheduleWithFixedDelay'),
}


def name(token):
    return token.strip('"').split(".")[-1]


def main():
    tree, q1, a3, out = map(Path, sys.argv[1:5])
    java = list(tree.rglob("*.java")) + list(tree.rglob("*.kt"))
    by_path = {str(p): p for p in java}
    text = {}
    local_owner, binder_owner = {}, {}
    for p in java:
        if "/tests/" in str(p) or "/robotests/" in str(p) or "/fakes/" in str(p):
            continue
        t = p.read_text(errors="replace")
        text[p] = t
        for x in LOCAL_PUT.findall(t):
            local_owner.setdefault(name(x), p)
        for x in BINDER_PUT.findall(t):
            binder_owner.setdefault(name(x), p)
    classes = [l.split("\t") for l in q1.read_text().splitlines()[1:]]
    started = {l.split("\t")[0]: l.split("\t")[2] for l in a3.read_text().splitlines()[1:] if not l.startswith("#")}
    files_of = {}
    for row in classes:
        fqn = row[0]
        rel = fqn.replace(".", "/")
        own = [p for p in text if str(p).endswith(("/" + rel + ".java", "/" + rel + ".kt"))]
        if own:
            base = own[0]
            stem = base.stem
            files_of[fqn] = [base] + sorted(q for q in base.parent.glob(stem + "*" + base.suffix) if q != base and q in text)
        else:
            files_of[fqn] = []
    path_to_class = {}
    for fqn, files in files_of.items():
        for p in files:
            path_to_class.setdefault(p, fqn)
    owner_class = lambda p: path_to_class.get(p, str(p.relative_to(tree)).split("/java/")[-1].removesuffix(".java").replace("/", "."))
    edges = defaultdict(set)
    rows = []
    for row in classes:
        fqn, q1_dest = row[0], row[5] if len(row) > 5 else ""
        files = files_of[fqn]
        src = "\n".join(text[p] for p in files)
        local = sorted({owner_class(local_owner[name(x)]) if name(x) in local_owner else name(x) + "?" for x in LOCAL_GET.findall(src)})
        binder = sorted({(owner_class(binder_owner[name(x)]) if name(x) in binder_owner else name(x)) for x in BINDER_GET.findall(src)})
        for dep in local + binder:
            if dep != fqn:
                edges[dep].add(fqn)
        sched = [k for k, rx in SCHEDULE.items() if rx.search(src)]
        rows.append([fqn, started.get(fqn, "?"), q1_dest, str(len(files)), str(len(NATIVE.findall(src))),
                     str(len(set(ACTIONS.findall(src)))), str(len(CALLBACK.findall(src))), str(len(REFLECT.findall(src))), ",".join(sched) or "-",
                     ";".join(d.split(".")[-1] for d in local) or "-", ";".join(b.split(".")[-1] for b in binder) or "-"])
    by_fqn = {r[0]: r for r in rows}
    head = ["component", "iniciado_b55", "destino_q1", "arquivos", "jni", "broadcasts", "callbacks", "reflexao", "agendado",
            "local_deps", "binder_deps", "dependentes_iniciados", "dependencia_invisivel"]
    out_rows = []
    for r in rows:
        users = sorted(u for u in edges.get(r[0], ()) if by_fqn.get(u, [None, "?"])[1] == "sim")
        flag = "sim" if users and "sob demanda" in r[2].lower() else "-"
        out_rows.append(r + [";".join(u.split(".")[-1] for u in users) or "-", flag])
    out.write_text("\n".join(["\t".join(head)] + ["\t".join(r) for r in out_rows]) + "\n")
    missing = [r[0] for r in rows if r[3] == "0"]
    flagged = [r[0].split(".")[-1] for r in out_rows if r[-1] == "sim"]
    print(f"{len(rows)} classes, {len(missing)} sem fonte no tree: {', '.join(m.split('.')[-1] for m in missing)}")
    print(f"sob demanda com dependentes iniciados: {len(flagged)}: {', '.join(flagged)}")


if __name__ == "__main__":
    main()
