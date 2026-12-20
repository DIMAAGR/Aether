#!/usr/bin/env python3
"""Join B2 to preserved b55 offers. Never a runtime service allowlist."""
import csv
import hashlib
from pathlib import Path
import re
import sys

from matriz_b2 import read

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "tests/differential"))
from service_inventory import inventory


def symbol(name):
    return re.fullmatch(r"[A-Z][A-Z0-9_]*", name) is not None


def sessions(batch):
    if (batch / "launch.tsv").read_bytes() != (HERE / "baseline-b55-launch.tsv").read_bytes():
        raise ValueError("unexpected b55 launch record")
    cases = [row["case"] for row in read("baseline-b55-launch.tsv")]
    if sorted(p.name for p in batch.glob("launch-*")) != cases:
        raise ValueError("incomplete or extra launches")
    sources = read("ofertas-g10-fontes.tsv")
    if [r["case"] for r in sources] != cases or len({r["session"] for r in sources}) != len(cases):
        raise ValueError("ambiguous b55 sessions")
    for case, source in zip(cases, sources, strict=True):
        directory, = (batch / case).glob("activity-*")
        if directory.is_symlink() or directory.name != source["session"]:
            raise ValueError("unexpected or linked session")
        for name, field in (("authority.stderr", "authority_sha256"), ("activation.jsonl", "activation_sha256")):
            if hashlib.sha256((directory / name).read_bytes()).hexdigest() != source[field]:
                raise ValueError(f"changed {name} in {case}")
        yield inventory(directory)


def resolve(rows, publications):
    # A symbol is local to its class. A dash denotes an additional DEX publication.
    names = {r["component"]: r["nomes_binder"].split(";") for r in rows
             if r["classe_responsabilidade"] == "sob demanda"}
    for item in publications:
        fields = names[item["component"]]
        key = item["simbolo_b2"]
        if key == "-":
            fields.append(item["binder"])
        elif symbol(key) and fields.count(key) == 1:
            fields[fields.index(key)] = item["binder"]
        else:
            raise ValueError(f"unmatched B2 symbol {key}")
    for row in rows:
        if row["component"] in names:
            row = dict(row, nomes_binder=";".join(names[row["component"]]))
        yield row


def project(rows, launches):
    owners = set()
    for row in rows:
        for name in row["nomes_binder"].split(";"):
            if name == "-" or symbol(name):
                continue
            if name in owners:
                raise ValueError(f"ambiguous publisher for {name}")
            owners.add(name)
    for row in rows:
        if row["classe_responsabilidade"] != "sob demanda":
            continue
        for name in row["nomes_binder"].split(";"):
            if name not in owners:
                yield row["component"], name, "símbolo", "-", "-", "-"
                continue
            offered = app = other = 0
            for launch in launches:
                offers = [o for o in launch["offers"] if o["name"] == name]
                if len(offers) > 1:
                    raise ValueError(f"multiple generations for {name} in {launch['generation']}")
                if offers:
                    offered += 1
                    calls = offers[0]["first"]
                    app += any(c["app"] for c in calls)
                    other += any(not c["app"] for c in calls)
            yield row["component"], name, "nome", offered, app, other


if __name__ == "__main__":
    matrix = list(resolve(read("matriz-b2.tsv"), read("publicacoes-g10.tsv")))
    rows = list(project(matrix, list(sessions(Path(sys.argv[1])))))
    if len({row[0] for row in rows}) != 89 or any(row[2] != "nome" for row in rows):
        raise ValueError("review B2 on-demand coverage")
    out = csv.writer(sys.stdout, delimiter="\t", lineterminator="\n")
    out.writerow(["component", "binder", "tipo", "sessoes_oferta", "sessoes_app", "sessoes_outros"])
    out.writerows(rows)
