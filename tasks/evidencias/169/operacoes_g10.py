"""Check the reviewed A4 edges against local Android 15 r1 source files."""
import hashlib
from pathlib import Path
import re
import sys

from matriz_b2 import read

HERE = Path(__file__).resolve().parent


def check(root):
    sources = {}
    for entry in (HERE / "operacoes-g10.sha256").read_text().splitlines():
        digest, name = entry.split()
        data = (root / name).read_bytes()
        if name in sources or hashlib.sha256(data).hexdigest() != digest:
            raise ValueError(f"duplicate or changed source: {name}")
        sources[name] = data.decode().splitlines()

    a2 = {row["component"]: row for row in read("responsabilidades-a2.tsv")}
    pending = {
        (row["component"], consumer)
        for row in read("ofertas-g10.tsv")
        for consumer in row["dependentes_iniciados_a4"].split(";")
        if consumer not in {"-", "?"}
    }
    edges = len(pending)
    sites = set()
    for row in read("operacoes-g10.tsv"):
        component, consumer = row["component"], row["consumidor"]
        pending.remove((component, consumer))
        owner = a2[component]
        if not row["operacao"].strip() or consumer not in owner["dependentes_iniciados"].split(";"):
            raise ValueError(row)
        for site in row["consultas_java_r1"].split(";"):
            name, line, method, arg = site.split(":")
            if name not in (consumer + ".java", consumer + "Impl.java", consumer + "ShellCommand.java"):
                raise ValueError(site)
            start = int(line) - 1
            if start < 0 or (name, start) in sites:
                raise ValueError(site)
            sites.add((name, start))
            context = arg.startswith("Context.")
            if context:
                allowed = arg[8:] in owner["binder_publica"].split(";")
                call = r"(?:(?:\w+\s*\.)?getSystemService|ServiceManager\s*\.(?:getService|getServiceOrThrow|checkService|waitForService))"
            else:
                allowed = arg.endswith(".class") and arg.split(".")[-2] in owner["local_publica"].split(";")
                call = r"LocalServices\s*\.getService"
            lines = sources[name]
            snippet = "\n".join(lines[start:start + 3])
            match = re.search(call + r"\(\s*" + re.escape(arg) + r"\s*\)", snippet)
            if not allowed or not method or not match or match.start() >= len(lines[start]):
                raise ValueError(site)
    if pending:
        raise ValueError(pending)
    print(f"{edges} edges, {len(sites)} lookups, {len(sources)} source hashes")


if __name__ == "__main__":
    check(Path(sys.argv[1]))
