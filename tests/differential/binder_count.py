#!/usr/bin/env python3
"""AET-169: resumo do contador Binder sob demanda (AETHER_TEST_BINDER_COUNT=1).

Lê o authority.stderr de uma ou mais sessões e escreve um TSV com as chamadas por
remetente, destino, interface, código e oneway, e as consultas sem binder
(`contrato ausente`). Uma sessão sem `binder-count-end` é incompleta: o
processo da autoridade não terminou em ordem e os totais seriam parciais.

Uso: binder_count.py [--aidl aidl/r1-transactions.tsv] SESSION_DIR... > contagem.tsv
Com --aidl, a coluna `metodo` nomeia o código pela tabela r1 do G4.
Saída 0 só se todas as sessões estiverem completas.
"""
import re
import sys
from collections import Counter
from pathlib import Path

CALL = re.compile(r"^binder-count sender=(\S+) target=(\S+) interface=(\S+) code=(\d+) oneway=([01]) n=(\d+)$")
ABSENT = re.compile(r"^binder-absent sender=(\S+) name=(\S+) n=(\d+)$")
END = re.compile(r"^binder-count-end keys=(\d+) absent=(\d+)$")


def read(session):
    calls, absent, end = Counter(), Counter(), None
    text = (Path(session) / "authority.stderr").read_text(errors="replace")
    for line in text.splitlines():
        if m := CALL.match(line):
            calls[m.groups()[:5]] += int(m[6])
        elif m := ABSENT.match(line):
            absent[m.groups()[:2]] += int(m[3])
        elif m := END.match(line):
            end = (int(m[1]), int(m[2]))
    if end != (len(calls), len(absent)):
        raise ValueError(f"{session}: incomplete count (end={end}, keys={len(calls)}, absent={len(absent)})")
    return calls, absent


def methods(path):
    table = {}
    for line in Path(path).read_text().splitlines():
        if line.startswith("#") or line.startswith("descriptor\t"):
            continue
        descriptor, code, name, _ = line.split("\t")
        table[(descriptor, code)] = name
    return table


def main(sessions, aidl=None):
    names = methods(aidl) if aidl else {}
    total, missing, ok = Counter(), Counter(), True
    for session in sessions:
        try:
            calls, absent = read(session)
        except (OSError, ValueError) as error:
            print(f"# {error}", file=sys.stderr)
            ok = False
            continue
        total.update(calls)
        missing.update(absent)
    n = len(sessions)
    print(f"# AET-169 contagem Binder; {n} sessões; média por sessão")
    print("tipo\tremetente\tdestino\tinterface\tcodigo\tmetodo\toneway\ttotal\tmedia")
    for (sender, target, interface, code, oneway), count in sorted(total.items(), key=lambda x: -x[1]):
        method = names.get((interface, code), "-")
        print(f"call\t{sender}\t{target}\t{interface}\t{code}\t{method}\t{oneway}\t{count}\t{count / n:.1f}")
    for (sender, name), count in sorted(missing.items(), key=lambda x: -x[1]):
        print(f"absent\t{sender}\t{name}\t-\t-\t-\t-\t{count}\t{count / n:.1f}")
    return 0 if ok else 1


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    args = sys.argv[1:]
    aidl = None
    if args[:1] == ["--aidl"] and len(args) >= 3:
        aidl, args = args[1], args[2:]
    sys.exit(main(args, aidl))
