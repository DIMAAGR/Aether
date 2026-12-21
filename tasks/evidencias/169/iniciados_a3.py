#!/usr/bin/env python3
"""AET-169 A3: which of the 146 classes the SystemServer really started.

Usage: iniciados_a3.py SYSTEMSERVER_JAVA Q1_TSV MANAGED_STDERR [...]

SYSTEMSERVER_JAVA is android-15.0.0_r1 services/java/com/android/server/
SystemServer.java (sha256 prefix 9c25841942a67ba8, checked). Each
traceBegin("Name") ... traceEnd() block of it is mapped to the classes it
starts: startService(X.class), startService(CONSTANT), startServiceFromJar,
X.main(...), new X(...). A class counts as started in a session when:

- ssm: "SystemServiceManager: Starting <class>" (or its $Lifecycle) is logged;
- trace: "SystemServerTiming: <Name> took" is logged for a block that starts it;
- tag: a log line carries its simple name as a tag (" Name: "), which only
  shows the class ran, without telling who constructed it.

Classes with none of these are split into "componente interno" (the static
map names a parent that started) and "não iniciado". The first pass counted
only ssm, which wrongly marked PackageManagerService, ActivityManagerService
and WindowManagerService as not started.
"""
import hashlib, re, sys
from pathlib import Path

DIGEST = "9c25841942a67ba8"
BEGIN = re.compile(r't\.traceBegin\("([A-Za-z0-9_]+)"\)')
CONST = re.compile(r'static final String ([A-Z0-9_]+)\s*=\s*\n?\s*"([A-Za-z0-9_.$]+)"')
STARTS = [re.compile(p) for p in (
    r'startService\(\s*([A-Z][A-Za-z0-9_]*)(?:\.Lifecycle|\$Lifecycle)?\.class',
    r'startService\(\s*([A-Z][A-Za-z0-9_]*)\.[A-Z][A-Za-z0-9_]*\.class',
    r'startService(?:FromJar)?\(\s*([A-Z][A-Z0-9_]+)\s*[,)]',
    r'\b([A-Z][A-Za-z0-9_]*)\.main\(',
    r'\b([A-Z][A-Za-z0-9_]*)\.Lifecycle\.startService\(',
    r'new ([A-Z][A-Za-z0-9_]*)\(',
)]


def blocks(source):
    consts = {k: v.split(".")[-1].split("$")[0] for k, v in CONST.findall(source)}
    out = {}
    for m in BEGIN.finditer(source):
        end = source.find("traceEnd()", m.end())
        body = source[m.end():end if end > 0 else m.end() + 2000]
        names = set()
        for p in STARTS:
            for n in p.findall(body):
                names.add(consts.get(n, n))
        out.setdefault(m.group(1), set()).update(names)
    return out


def main():
    java, q1, logs = Path(sys.argv[1]), Path(sys.argv[2]), [Path(p) for p in sys.argv[3:]]
    source = java.read_text()
    if hashlib.sha256(source.encode()).hexdigest()[:16] != DIGEST:
        sys.exit("SystemServer.java não é o r1 esperado")
    traces = blocks(source)
    rows = [l.split("\t") for l in q1.read_text().splitlines()]
    head, rows = rows[0], rows[1:]
    per_log = []
    for log in logs:
        text = log.read_text(errors="replace")
        ssm = {n.split(".")[-1].split("$")[0] for n in re.findall(r"SystemServiceManager: Starting ([A-Za-z0-9_.$]+)", text)}
        timed = set(re.findall(r"SystemServerTiming: ([A-Za-z0-9_]+) took", text))
        by_trace = {}
        for name in timed:
            for cls in traces.get(name, ()):
                by_trace.setdefault(cls, name)
        tags = set(re.findall(r" [VDIWEF] ([A-Za-z0-9_]+)\s*: ", text))
        per_log.append((ssm, by_trace, tags))
    out = ["\t".join(["component", "iniciado_b54_q1", "iniciado_b55", "evidencia", "sessoes_concordantes"])]
    counts = {}
    for row in rows:
        cls = row[0].split(".")[-1]
        verdicts = []
        for ssm, by_trace, tags in per_log:
            if cls in ssm:
                verdicts.append(("sim", "ssm"))
            elif cls in by_trace:
                verdicts.append(("sim", "trace:" + by_trace[cls]))
            elif cls in tags:
                verdicts.append(("sim", "tag"))
            else:
                verdicts.append(("não identificado", "-"))
        state, how = verdicts[0]
        agree = sum(v[0] == state for v in verdicts)
        counts[(row[1], state)] = counts.get((row[1], state), 0) + 1
        out.append("\t".join([row[0], row[1], state, how, f"{agree}/{len(verdicts)}"]))
    for (old, new), n in sorted(counts.items()):
        out.append(f"# q1={old} b55={new}: {n}")
    print("\n".join(out))


if __name__ == "__main__":
    main()
