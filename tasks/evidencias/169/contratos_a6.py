#!/usr/bin/env python3
"""AET-169 A6: the public service contracts an app outside the catalog can use.

Usage: contratos_a6.py SYSTEMSERVICEREGISTRY CONTEXT A2_TSV OUT_TSV [APK ...]

SYSTEMSERVICEREGISTRY and CONTEXT are android-15.0.0_r1
core/java/android/app/SystemServiceRegistry.java (sha256 753ccf26115d4491…)
and core/java/android/content/Context.java. Each registerService block gives
the Context constant, the manager class, the AIDL interface and the Binder
name it looks up. The Context declaration says whether the constant is public
SDK, @SystemApi or @hide. The publisher comes from the binder_publica column
of the A2 inventory; its domain from A9.

APKs are read statically: only the string table of every classes*.dex in the
ZIP is parsed (no code is run). An app that names "audio" can call
getSystemService(Context.AUDIO_SERVICE), because javac inlines the constant.
A string hit marks a possible use, never a proven call.
"""
import re, struct, sys, zipfile
from pathlib import Path

BLOCK = re.compile(r'registerService\(\s*Context\.([A-Z_0-9]+)\s*,\s*([\w.]+)\.class(.*?)(?=\n\s*registerService\(|\n\s*sServiceRegistry|\Z)', re.S)
AIDL = re.compile(r'\b(I[A-Z]\w+)\.Stub\.asInterface')
LOOKUP = re.compile(r'ServiceManager\.(?:getServiceOrThrow|getService|checkService|waitForService)\(\s*(Context\.[A-Z_0-9]+|"[^"]+")')
CONST = re.compile(r'((?:/\*\*(?:(?!\*/).)*\*/\s*)?(?:@[\w.]+(?:\([^)]*\))?\s*)*)public static final String ([A-Z_0-9]+)\s*=\s*"([^"]+)"', re.S)


def dex_strings(data):
    count, offset = struct.unpack_from("<II", data, 0x38)
    out = set()
    for i in range(count):
        (at,) = struct.unpack_from("<I", data, offset + 4 * i)
        # skip the ULEB128 length, then read MUTF-8 up to NUL
        while data[at] & 0x80:
            at += 1
        at += 1
        end = data.index(b"\0", at)
        out.add(data[at:end].decode("utf-8", "replace"))
    return out


def apk_strings(path):
    found = set()
    with zipfile.ZipFile(path) as z:
        for name in z.namelist():
            if re.fullmatch(r"classes\d*\.dex", name):
                found |= dex_strings(z.read(name))
    return found


def main():
    reg, ctx, a2, out = map(Path, sys.argv[1:5])
    apks = [Path(p) for p in sys.argv[5:]]
    consts = {}
    for doc, name, value in CONST.findall(ctx.read_text()):
        vis = "SystemApi" if "@SystemApi" in doc else "hide" if "@hide" in doc else "public"
        consts[name] = (value, vis)
    publishers = {}
    domain = {}
    rows = [l.split("\t") for l in a2.read_text().splitlines()]
    ix = {k: i for i, k in enumerate(rows[0])}
    for r in rows[1:]:
        for b in r[ix["binder_publica"]].split(";"):
            if b != "-":
                publishers.setdefault(b, r[0].split(".")[-1])
                if b in consts:
                    publishers.setdefault(consts[b][0], r[0].split(".")[-1])
        domain[r[0].split(".")[-1]] = r[ix["dominio"]]
    used = {p.name: apk_strings(p) for p in apks}
    head = ["contexto", "nome", "visibilidade", "manager", "aidl", "binder", "publicador_146", "dominio"] + list(used)
    lines = ["\t".join(head)]
    seen = set()
    for const, manager, body in BLOCK.findall(reg.read_text()):
        if const in seen:
            continue
        seen.add(const)
        value, vis = consts.get(const, ("?", "?"))
        aidl = ";".join(sorted(set(AIDL.findall(body)))) or "-"
        names = sorted({consts.get(x.split(".")[-1], (x.strip('"'), ""))[0] if x.startswith("Context.") else x.strip('"')
                        for x in LOOKUP.findall(body)})
        # "indireto": the manager finds its Binder itself (or has none) outside the registry block.
        binder = ";".join(names) or "indireto"
        pub = publishers.get(const) or next((publishers[n] for n in names if n in publishers), "-")
        lines.append("\t".join([const, value, vis, manager.split(".")[-1], aidl, binder, pub, domain.get(pub, "-")]
                               + ["sim" if value in s else "-" for s in used.values()]))
    out.write_text("\n".join(lines) + "\n")
    body = [l.split("\t") for l in lines[1:]]
    print(f"{len(body)} serviços registrados; públicos {sum(r[2] == 'public' for r in body)}, "
          f"SystemApi {sum(r[2] == 'SystemApi' for r in body)}, hide {sum(r[2] == 'hide' for r in body)}; "
          f"com publicador entre as 146: {sum(r[6] != '-' for r in body)}; Binder indireto ou ausente no registro: {sum(r[5] == 'indireto' for r in body)}")
    for i, name in enumerate(used, start=8):
        print(f"{name}: {sum(r[i] == 'sim' for r in body)} nomes de serviço citados")


if __name__ == "__main__":
    main()
