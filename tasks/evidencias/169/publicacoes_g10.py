#!/usr/bin/env python3
"""Print the DEX context of B2's unresolved Binder publications for manual review."""
from collections import deque
import hashlib
import json
from pathlib import Path
import subprocess
import sys

from ofertas_g10 import HERE, read, symbol
from service_edges import CALL, HEADER, METHOD, outer


def sites(lines, roots):
    context = deque(maxlen=8)
    owner = method = None
    for line in lines:
        if line.startswith(b"  Class descriptor") and (m := HEADER.match(line)):
            owner = m[1].decode().replace("/", ".")
            method = None
        elif owner and outer(owner) in roots:
            if b"|[" in line and (m := METHOD.match(line)):
                context.clear()
                method = m[1].decode()
            elif b"|" in line:
                context.append(line.split(b"|", 1)[1].decode(errors="replace").rstrip())
                if method == "<clinit>" and b"sput-object" in line and b".SERVICE_NAME:" in line:
                    print(owner, method, *context, sep="\n")
                if (b": invoke-" in line and (m := CALL.match(line))
                        and (m[2] == b"publishBinderService" or (m[1], m[2]) == (b"android/os/ServiceManager", b"addService"))
                        and b":(Ljava/lang/String;" in line):
                    print(owner, method, *context, sep="\n")


if __name__ == "__main__":
    dexdump, assets, session = sys.argv[1:]
    roots = {r["component"] for r in read("matriz-b2.tsv") if r["classe_responsabilidade"] == "sob demanda"
             and any(symbol(n) for n in r["nomes_binder"].split(";"))}
    roots.add("com.android.server.SystemServer")
    records = [json.loads(line) for line in (HERE.parent / "125/services-r1.jsonl").read_text().splitlines()]
    if roots - {r["name"] for r in records}:
        raise ValueError("missing AET-125 class")
    for jar, digest in sorted({(r["jar"], r["sha256"]) for r in records if r["name"] in roots}):
        base = (Path(session) / "session/apex/com.android.adservices/javalib"
                if jar in {"service-adservices.jar", "service-sdksandbox.jar"} else Path(assets))
        path = base / jar
        if hashlib.sha256(path.read_bytes()).hexdigest() != digest:
            raise ValueError(f"unexpected {jar}")
        print(jar, digest)
        with subprocess.Popen([dexdump, "-d", path], stdout=subprocess.PIPE) as proc:
            sites(proc.stdout, roots)
            if proc.wait():
                raise ValueError(f"incomplete {jar}")
