#!/usr/bin/env python3
"""AET-169 G4: tabelas de transação AIDL r1 (descritor, código, método, oneway).

Lê arquivos .aidl de android-15.0.0_r1 e aplica a regra do compilador AIDL:
o código é IBinder.FIRST_CALL_TRANSACTION (1) mais a posição do método na
interface, a menos que os métodos declarem ids explícitos (`= N`), caso em que
todos declaram. `oneway interface` torna todos os métodos oneway.

Os arquivos são entrada não confiável: só são lidos como texto. Rode com -I.

Uso: python3 -I aidl_tables.py ARQUIVO.aidl... > r1-transactions.tsv
"""
import hashlib
import re
import sys
from pathlib import Path

FIRST_CALL_TRANSACTION = 1


def strip_comments(text):
    out, i, n = [], 0, len(text)
    while i < n:
        if text.startswith("//", i):
            i = text.find("\n", i)
            i = n if i < 0 else i
        elif text.startswith("/*", i):
            j = text.find("*/", i + 2)
            i = n if j < 0 else j + 2
            out.append(" ")
        elif text[i] == '"':
            j = i + 1
            while j < n and text[j] != '"':
                j += 2 if text[j] == "\\" else 1
            out.append(text[i:j + 1])
            i = j + 1
        else:
            out.append(text[i])
            i += 1
    return "".join(out)


def strip_annotations(text):
    """Remove @Name and @Name(...), with balanced parentheses and strings."""
    out, i, n = [], 0, len(text)
    while i < n:
        m = re.compile(r"@[A-Za-z_][\w.]*").match(text, i) if text[i] == "@" else None
        if not m:
            out.append(text[i])
            i += 1
            continue
        i = m.end()
        j = i
        while j < n and text[j].isspace():
            j += 1
        if j < n and text[j] == "(":
            depth, j = 0, j
            while j < n:
                if text[j] == '"':
                    j += 1
                    while j < n and text[j] != '"':
                        j += 2 if text[j] == "\\" else 1
                elif text[j] == "(":
                    depth += 1
                elif text[j] == ")":
                    depth -= 1
                    if depth == 0:
                        j += 1
                        break
                j += 1
            i = j
        out.append(" ")
    return "".join(out)


def interface(path):
    raw = Path(path).read_text(errors="replace")
    text = strip_annotations(strip_comments(raw))
    package = re.search(r"\bpackage\s+([\w.]+)\s*;", text)
    head = re.search(r"\b(oneway\s+)?interface\s+(\w+)\s*\{", text)
    if not package or not head:
        raise ValueError(f"{path}: no package or interface")
    descriptor = f"{package[1]}.{head[2]}"
    all_oneway = bool(head[1])
    body, depth, i = [], 1, head.end()
    while i < len(text) and depth:
        c = text[i]
        depth += c == "{"
        depth -= c == "}"
        if depth:
            body.append(c)
        i += 1
    # Statements at depth 0 of the interface body; nested types are skipped.
    statements, current, depth = [], [], 0
    for c in "".join(body):
        if c in "{(<":
            depth += 1
        elif c in "})>":
            depth -= 1
        if c == ";" and depth == 0:
            statements.append("".join(current).strip())
            current = []
        elif c == "}" and depth == 0:
            current = []  # end of a nested parcelable or enum
        else:
            current.append(c)
    methods = []
    for statement in statements:
        if not statement or re.match(r"(const|parcelable|enum|union)\b", statement):
            continue
        m = re.match(r"(oneway\s+)?(.+?)\s+(\w+)\s*\((.*)\)\s*(?:=\s*(\d+))?$", statement, re.S)
        if not m:
            raise ValueError(f"{path}: unparsed statement {statement[:80]!r}")
        methods.append((m[3], bool(m[1]) or all_oneway, m[5]))
    explicit = [m for m in methods if m[2] is not None]
    if explicit and len(explicit) != len(methods):
        raise ValueError(f"{path}: mixed explicit and implicit ids")
    rows = []
    for index, (name, oneway, ident) in enumerate(methods):
        code = int(ident) if ident is not None else FIRST_CALL_TRANSACTION + index
        rows.append((descriptor, code, name, oneway))
    codes = [r[1] for r in rows]
    if len(set(codes)) != len(codes):
        raise ValueError(f"{path}: duplicate transaction codes")
    return rows, hashlib.sha256(raw.encode()).hexdigest()[:16]


def main(paths):
    print("# AET-169 G4: transações AIDL android-15.0.0_r1; código = FIRST_CALL_TRANSACTION + posição, salvo ids explícitos")
    sources = []
    table = []
    for path in paths:
        rows, digest = interface(path)
        sources.append(f"{Path(path).name}:{digest}")
        table.extend(rows)
    print("# fontes (sha256/16): " + " ".join(sources))
    print("descriptor\tcode\tmethod\toneway")
    for descriptor, code, name, oneway in sorted(table):
        print(f"{descriptor}\t{code}\t{name}\t{int(oneway)}")


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    main(sys.argv[1:])
