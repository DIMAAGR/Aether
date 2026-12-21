#!/usr/bin/env python3
"""G10.2/3: SDK/AIDL invokes in the nine A6 APKs and conservative lookups.

The raw SDK dexdump output is the input. An invoke is static evidence, possibly
inside unreachable library code. No SDK method is treated as a Binder code.
"""
import argparse
import collections
import csv
import hashlib
from pathlib import Path
import re

HERE = Path(__file__).resolve().parent
FACADES = frozenset("audio clipboard font location notification power dropbox serial uimode search slice usagestats".split())
REGISTRY_SHA = "753ccf26115d44914f202f457ef240ea37d987f2a4235af9bdd89399050e2899"
OPENED = re.compile(r"^Opened '(.+?)', DEX version '\d+'$")
METHOD = re.compile(r"\|\[[0-9a-f]+\] (\S+)$")
INSTRUCTION = re.compile(r"^([a-f0-9]+):.*\|([0-9a-f]+): (.*)$")
INVOKE = re.compile(r"^invoke-(\S+) \{([^}]*)\}, (L[^;]+;)\.(\S+) // method@")
CONST_STRING = re.compile(r'^const-string(?P<jumbo>/jumbo)? (v\d+), "([^"\\]+)" // string@')
CONST_CLASS = re.compile(r"^const-class (v\d+), (L[^;]+;) // type@")
# r1 indirect managers already verified in G10.2d and G10.2f.
EXTRA_AIDL = {"audio": "Landroid/media/IAudioService;", "clipboard": "Landroid/content/IClipboard;"}
# Current A6 cohort, checked against each APK ZIP's DEX entries.
DEX_COUNTS = {"calculator-10-foss-release.apk": 1, "aosp-music.apk": 1,
              "desk-clock-1-8.apk": 1, "uptodown-org.fossify.musicplayer.apk": 4,
              "F-Droid.apk": 3, "org.fossify.musicplayer.apk": 2,
              "org.fossify.notes.apk": 1, "com.darkempire78.opencalculator.apk": 1,
              "Music.apk": 1}


def table(file, *, comment=False):
    with file.open() as handle:
        if comment:
            next(handle)
        return list(csv.DictReader(handle, delimiter="\t"))


def class_descriptor(qualified):
    return 'L' + qualified.replace('.', '/') + ';'


def read_contracts(registry):
    raw = registry.read_bytes()
    if hashlib.sha256(raw).hexdigest() != REGISTRY_SHA:
        raise ValueError("unexpected SystemServiceRegistry r1")
    text = raw.decode()
    imports = {}
    for qualified in re.findall(r"^import ([\w.]+);", text, re.M):
        short = qualified.rsplit('.', 1)[-1]
        if short in imports and imports[short] != qualified:
            raise ValueError(f"ambiguous import {short}")
        imports[short] = qualified
    a6 = table(HERE / "contratos-a6.tsv")
    b2 = table(HERE / "matriz-b2.tsv", comment=True)
    offers = table(HERE / "ofertas-g10.tsv")
    responsibilities = {row["component"] for row in b2 if row["classe_responsabilidade"] == "sob demanda"}
    if len(responsibilities) != 89:
        raise ValueError("unexpected B2 responsibility cohort")
    by_name = collections.defaultdict(set)
    for row in offers:
        by_name[row["binder"]].add(row["component"])
    matches = collections.defaultdict(set)
    names = collections.defaultdict(set)
    managers = collections.defaultdict(set)
    coverage = {("responsabilidade", owner): set() for owner in responsibilities}
    coverage.update({("fachada", name): set() for name in FACADES})
    for row in a6:
        name, manager, aidl, publisher = (row[key] for key in ("nome", "manager", "aidl", "publicador_146"))
        owners = {owner for owner in responsibilities if owner.rsplit(".", 1)[-1] == publisher}
        for binder in [name, *row["binder"].split(";")]:
            owners.update(by_name[binder] & responsibilities)
        keys = {("responsabilidade", owner) for owner in owners}
        if name in FACADES:
            keys.add(("fachada", name))
        if not keys:
            continue
        classes = {class_descriptor(imports.get(item, "android.app." + item))
                   for item in [manager, *aidl.split(";")] if item not in {"-", "IBinder"}}
        if name in EXTRA_AIDL:
            classes.add(EXTRA_AIDL[name])
        manager_class = class_descriptor(imports.get(manager, "android.app." + manager))
        if manager != "IBinder":
            managers[manager_class].update(keys)
        names[name].update(keys)
        for key in keys:
            coverage[key].update(classes)
        for klass in classes:
            matches[klass].update(keys)
    return matches, names, managers, coverage, list(a6[0])[8:], offers


def app_name(path):
    name = Path(path).name
    return "F-Droid.apk" if name == "org.fdroid.fdroid.apk" else name


def register(rows, key, example):
    if key in rows:
        rows[key] = rows[key][0] + 1, rows[key][1]
    else:
        rows[key] = 1, example


def base_class(klass):
    return klass.split('$', 1)[0].rstrip(';') + ';'


def lookup(previous, pc, registers, operation):
    if previous is None:
        return None
    end, register, kind, target = previous
    signature = {"nome": "getSystemService:(Ljava/lang/String;)Ljava/lang/Object;",
                 "classe": "getSystemService:(Ljava/lang/Class;)Ljava/lang/Object;"}[kind]
    if operation != signature:
        return None
    # The SDK puts the receiver first and the single parameter last. Only
    # trust an immediately adjacent const into that exact parameter register.
    regs = re.findall(r"v\d+", registers)
    if end == int(pc, 16) and len(regs) == 2 and regs[-1] == register:
        return kind, target
    return None


def scan(lines, source, matches, names, managers, sites, discoveries, seen):
    app = dex = caller = previous = None
    for line_no, line in enumerate(lines, 1):
        if line.startswith("Opened '"):
            opened = OPENED.fullmatch(line.rstrip())
            if not opened:
                raise ValueError("malformed DEX header")
            apk, _, dex = opened[1].partition(":")
            app = app_name(apk)
            dex = dex or "classes.dex"
            if not re.fullmatch(r"classes\d*\.dex", dex) or (app, dex) in seen:
                raise ValueError(f"ambiguous DEX {app}/{dex}")
            seen.add((app, dex))
            caller = previous = None
            continue
        if line.startswith("Class #"):
            caller = previous = None
            continue
        if "|[" in line and (method := METHOD.search(line.rstrip())):
            caller = method[1]
            previous = None
            continue
        if "|" not in line:
            continue
        instruction = INSTRUCTION.match(line.rstrip())
        if not instruction:
            continue
        address, pc, operation = instruction.groups()
        if instruction := CONST_STRING.match(operation):
            previous = int(pc, 16) + (3 if instruction[1] else 2), instruction[2], "nome", instruction[3]
            continue
        if instruction := CONST_CLASS.match(operation):
            previous = int(pc, 16) + 2, instruction[1], "classe", instruction[2]
            continue
        if instruction := INVOKE.match(operation):
            invoke_kind, registers, target, method = instruction.groups()
            if app is None or caller is None:
                raise ValueError("unbound invoke")
            example = dex, caller, address, pc, source, line_no
            # Nested SDK classes (e.g. PowerManager$WakeLock) remain separate
            # operation targets. Match the exact descriptor, not a simple name.
            for key in matches.get(base_class(target), ()):
                register(sites, (*key, app, target, method), example)
            if invoke_kind.startswith(('virtual', 'interface', 'super')):
                found = lookup(previous, pc, registers, method)
                if found:
                    kind, object_name = found
                    keys = names.get(object_name, ()) if kind == 'nome' else managers.get(object_name, ())
                    for key in keys:
                        register(discoveries, (*key, app, kind, object_name, target), example)
        previous = None


def scan_logs(paths, matches, names, managers, apks, dex_counts=None):
    sites, discoveries, seen = {}, {}, set()
    for path in paths:
        if (path.parent / "exit.txt").read_text().strip() != '0':
            raise ValueError(f"incomplete dexdump {path.parent.name}")
        with path.open(encoding="utf-8", errors="backslashreplace") as handle:
            scan(handle, path.parent.name, matches, names, managers, sites, discoveries, seen)
    if {app for app, _ in seen} != set(apks):
        raise ValueError("unexpected or missing APKs")
    if dex_counts is not None:
        expected = {(app, f"classes{index if index != 1 else ''}.dex")
                    for app, count in dex_counts.items() for index in range(1, count + 1)}
        if seen != expected:
            raise ValueError("unexpected or missing DEX entries")
    return sites, discoveries, seen


def write_rows(path, header, rows):
    with path.open('w') as handle:
        writer = csv.writer(handle, delimiter='\t', lineterminator='\n')
        writer.writerow(header)
        writer.writerows(rows)


def summary(coverage, sites, discoveries, offers):
    by_owner = collections.defaultdict(list)
    for row in offers:
        by_owner[row['component']].append(row)
    for (kind, name), classes in sorted(coverage.items()):
        relevant = {key: value for key, value in sites.items() if key[:2] == (kind, name)}
        looked = {key: value for key, value in discoveries.items() if key[:2] == (kind, name)}
        apps = sorted({key[2] for key in relevant})
        lookups = sorted({key[2] for key in looked})
        operations = {(key[3], key[4]) for key in relevant}
        status = 'invoke_estatico' if apps else ('consulta_estatica' if lookups else ('sem_invoke_direto' if classes else 'sem_classe_a6'))
        # Session counts are per name, never summed across aliases.
        b55 = [f"{row['binder']}={row['sessoes_oferta']}/{row['sessoes_app']}/{row['sessoes_outros']}"
               for row in by_owner[name]]
        yield (kind, name, ','.join(sorted(classes)) or '-', ';'.join(apps) or '-',
               len(operations), sum(v[0] for v in relevant.values()), ';'.join(lookups) or '-',
               sum(v[0] for v in looked.values()), ';'.join(b55) or '-', status)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--registry', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('logs', type=Path, nargs='+')
    args = parser.parse_args()
    matches, names, managers, coverage, apks, offers = read_contracts(args.registry)
    sites, discoveries, seen = scan_logs(args.logs, matches, names, managers, apks, DEX_COUNTS)
    suffix = ['dex_exemplo', 'consumidor_exemplo', 'offset', 'pc', 'evidencia', 'linha_log']
    write_rows(args.out / 'consumidores-g10.tsv',
               ['classe', 'nome', 'apk', 'alvo', 'operacao', 'invokes', *suffix],
               [(*key, value[0], *value[1]) for key, value in sorted(sites.items())])
    write_rows(args.out / 'descobertas-consumidores-g10.tsv',
               ['classe', 'nome', 'apk', 'tipo', 'valor', 'receptor', 'invokes', *suffix],
               [(*key, value[0], *value[1]) for key, value in sorted(discoveries.items())])
    write_rows(args.out / 'cobertura-consumidores-g10.tsv',
               ['classe', 'nome', 'classes_a6', 'apks_com_invokes', 'operacoes_distintas', 'invokes',
                'apks_com_consulta_estatica', 'consultas', 'b55_oferta/app/outros', 'situacao'],
               summary(coverage, sites, discoveries, offers))
    print(f"{len(apks)} APKs; {len(seen)} DEX; {len(coverage)} contratos; {len(sites)} combinações de contrato/APK/operação; {len(discoveries)} combinações de consulta estática")


if __name__ == '__main__':
    main()
