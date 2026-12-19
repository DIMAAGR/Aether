#!/usr/bin/env python3
"""AET-169 A7 (Q2): the persistent state of a hosted volume and its owners.

Usage: estado_a7.py VOLUME SOURCES_TREE A2_TSV OUT_TSV

VOLUME is a hosted Android volume after real sessions (the installed Counter:
target/differential/installed-<package>/volume). Every state file outside app
code, ART caches and the Aether object store is normalized (digits collapsed,
rotating logs and caches grouped by directory) and looked up:

- upstream: the classes of the 146 (A2) whose r1 source files contain its
  name as a string literal; for a name built at run time the directory
  literal is used instead;
- aether: the Rust files of src/ that name it, i.e. where the Core already
  reads or checks that state.

A file named by both an upstream class and the Core is where the Hybrid
regime needs one declared owner (ADR 085). The upstream column is evidence
of who names the file, not proof of who writes it.
"""
import re, sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
SKIP = re.compile(r"^/(objects|anchor|identity|keystore)(/|$)|^/data/(app|dalvik-cache)/|\.(dex|apk|odex|vdex|art)$|/oat/")
GROUP = re.compile(r"/(package_cache|procstats|recent_tasks|syncmanager-log|battery-history|dropbox|usagestats|spblob|netstats|job)/")


def normalize(path):
    m = GROUP.search(path)
    if m:
        return path[:m.end()] + "*"
    return re.sub(r"\d{2,}", "N", path)


def main():
    volume, tree, a2, out = map(Path, sys.argv[1:5])
    states = defaultdict(lambda: [0, 0])
    for p in volume.rglob("*"):
        if p.is_file():
            rel = "/" + str(p.relative_to(volume))
            if SKIP.search(rel):
                continue
            key = normalize(rel)
            states[key][0] += 1
            states[key][1] += p.stat().st_size
    rows = [l.split("\t") for l in a2.read_text().splitlines()]
    head, rows = rows[0], rows[1:]
    sources = {}
    for p in list(tree.rglob("*.java")) + list(tree.rglob("*.kt")):
        if not any(x in str(p) for x in ("/tests/", "/robotests/", "/fakes/")):
            sources[p] = p.read_text(errors="replace")
    class_of = {}
    for r in rows:
        rel = r[0].replace(".", "/")
        own = [p for p in sources if str(p).endswith(("/" + rel + ".java", "/" + rel + ".kt"))]
        if own:
            for q in [own[0]] + list(own[0].parent.glob(own[0].stem + "*" + own[0].suffix)):
                class_of.setdefault(q, r[0].split(".")[-1])
    rust = {p: p.read_text(errors="replace") for p in (ROOT / "src").rglob("*.rs")}
    rust.update({p: p.read_text(errors="replace") for p in (ROOT / "tools/android_session").glob("*.py")})
    lines = ["\t".join(["estado", "arquivos", "bytes", "chave_busca", "upstream_146", "upstream_outros", "aether", "dois_donos_potenciais"])]
    for key in sorted(states):
        base = key.rstrip("*").rstrip("/").split("/")[-1]
        # A short or generic name ("job", "stats") is searched as an exact literal.
        base = re.sub(r"\.(reservecopy|fallback|new|bak|tmp)$", "", base)
        base = re.sub(r"-(journal|wal|shm)$", "", base)
        probe = base if "N" not in base else key.rstrip("*").rstrip("/").split("/")[-2]
        if len(probe) < 4:
            probe = key.rstrip("*").rstrip("/").split("/")[-2]
        lit = '"' + probe + ('"' if len(probe) < 8 else "")
        hits = [p for p, t in sources.items() if lit in t]
        mine = sorted({class_of[p] for p in hits if p in class_of})
        other = sorted({p.stem for p in hits if p not in class_of})
        aether = sorted({str(p.relative_to(ROOT)) for p, t in rust.items() if probe in t})
        both = "sim" if (mine or other) and aether else "-"
        n, size = states[key]
        lines.append("\t".join([key, str(n), str(size), probe, ";".join(mine) or "-",
                                ";".join(other[:6]) + (f";+{len(other) - 6}" if len(other) > 6 else "") or "-",
                                ";".join(a.split("/")[-1] for a in aether[:6]) or "-", both]))
    out.write_text("\n".join(lines) + "\n")
    body = [l.split("\t") for l in lines[1:]]
    print(f"{len(body)} estados; com dono entre as 146: {sum(r[4] != '-' for r in body)}; "
          f"só fora das 146: {sum(r[4] == '-' and r[5] != '-' for r in body)}; sem dono no r1: "
          f"{sum(r[4] == '-' and r[5] == '-' for r in body)}; lidos também pelo Aether: {sum(r[7] == 'sim' for r in body)}")


if __name__ == "__main__":
    main()
