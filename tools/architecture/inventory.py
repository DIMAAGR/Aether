"""Hold the pre-campaign oracles fixed for AET-242 and later migration checks.

Only the historical inventory defines scope. Walking the checkout instead would
silently bless a deleted case or mistake a new TDD fixture for legacy material.
"""
import argparse
import csv
import hashlib
import json
import re
import sys
from collections import Counter, defaultdict
from pathlib import Path


def rows(path):
    with path.open(encoding="utf-8", newline="") as stream:
        return list(csv.DictReader(stream, delimiter="\t"))


def digest(data):
    return hashlib.sha256(data).hexdigest()


def protected(name):
    path = Path(name)
    return ("tests" in path.parts or "examples" in path.parts
            or name.startswith("tasks/evidencias/")
            or name in {"tools/release/verify_install.sh", "src/shared/testing.rs",
                        "src/shared/codecs/lzip_reference.lzma1"}
            or name.startswith("src/") and path.name == "tests.rs")


def source(root, name):
    path = root / name
    if (not path.is_file() or path.resolve() != root.resolve() / name
            or Path(name).is_absolute() or ".." in Path(name).parts):
        raise ValueError(name)
    return path


def fingerprint(path):
    return [digest(path.read_bytes()), bool(path.stat().st_mode & 0o111)]


# Keep the physical spelling for hashing. Counting braces in a substring
# would let a raw fixture, character or nested comment truncate an oracle.
TOKEN = re.compile(
    r'//[^\n]*|/\*|(?:br|cr|r)(#*)".*?"\1|"(?:\\.|[^"\\])*"|'
    r"'(?:\\.|[^'\\\n])'|\w+|\S", re.S)
COMMENT = re.compile(r'/\*|\*/')


def tokens(text):
    pos = 0
    while match := TOKEN.search(text, pos):
        pos = match.end()
        if match[0] == "/*":
            depth = 1
            while depth:
                marker = COMMENT.search(text, pos)
                if not marker:
                    raise ValueError("comentário incompleto")
                depth += 1 if marker[0] == "/*" else -1
                pos = marker.end()
        elif not match[0].startswith("//"):
            yield match


def blocks(path):
    text = path.read_bytes().decode()
    matches = list(tokens(text))
    words = [match[0] for match in matches]
    pairs = {}
    stack = []
    for i, word in enumerate(words):
        if word in ("[", "{"):
            stack.append(i)
        elif word in ("]", "}"):
            if not stack:
                raise ValueError(path)
            start = stack.pop()
            pairs[i] = start
            pairs[start] = i
    if stack:
        raise ValueError(path)

    def header(i):
        while i and words[i - 1] in ("async", "pub", "unsafe"):
            i -= 1
        while i and words[i - 1] == "]" and words[pairs[i - 1] - 1] == "#":
            i = pairs[i - 1] - 1
        return i

    modules = []
    for i, word in enumerate(words):
        while modules and modules[-1][0] <= i:
            modules.pop()
        if word == "mod" and words[i + 2:i + 3] == ["{"]:
            modules.append((pairs[i + 2], text[matches[header(i)].start():matches[i + 2].end()]))
        if word != "fn":
            continue
        start = header(i)
        if not any(words[j] == "test" and words[j - 1] in ("[", ":")
                   for j in range(start, i)):
            continue
        end = pairs[words.index("{", i)]
        body = text[matches[start].start():matches[end].end()]
        context = [module for _, module in modules]
        yield [words[i + 1], digest(json.dumps([context, body]).encode())]


def baseline(root):
    docs = root / "docs/research/reconstrucao"
    legacy = defaultdict(list)
    for row in rows(docs / "legado.tsv"):
        legacy[row["origem"]].append(row["nome"])
    expected = {row["caminho"]: row["sha256"] for row in rows(docs / "base.tsv")
                if protected(row["caminho"]) or row["caminho"] in legacy}
    if not expected or legacy.keys() - expected.keys():
        raise ValueError("base incompleta")
    return expected, {k: v for k, v in legacy.items() if k.endswith(".rs") and not protected(k)}


def require_names(name, cases, expected):
    # Recheck the original names even on read. A truncated list would
    # otherwise weaken the multiset comparison used to admit additions.
    if Counter(n for n, _ in cases) != Counter(expected):
        raise ValueError(name)


def freeze(root, output):
    files = {}
    expected, inline = baseline(root)
    for name, sha in expected.items():
        files[name] = fingerprint(source(root, name))
        if files[name][0] != sha:
            raise ValueError(name)
    cases = {}
    for name, names in inline.items():
        cases[name] = list(blocks(root / name))
        require_names(name, cases[name], names)
    with output.open("x", encoding="utf-8") as stream:
        json.dump({"files": files, "inline": cases}, stream, sort_keys=True)


def destination(root, name, moves):
    # Moving a Rust file to its own facade preserves the module identity.
    # Other destinations need a separate libtest identity proof.
    facade = str(Path(name).with_suffix("") / "mod.rs")
    if not (root / name).exists() and facade in moves.get(name, []):
        return facade
    return name


def check(root, output):
    saved = json.loads(output.read_bytes())
    expected, inline = baseline(root)
    shas = {k: v[0] for k, v in saved["files"].items()}
    if shas != expected or saved["inline"].keys() != inline.keys():
        raise ValueError("inventário divergente")
    for name, names in inline.items():
        require_names(name, saved["inline"][name], names)
    migrations = root / "docs/research/reconstrucao/indices/migracao.tsv"
    moves = {}
    if migrations.exists():
        moves = {r["origem"]: r["destinos"].split(",") for r in rows(migrations)}
    errors = []
    for name, original in saved["files"].items():
        try:
            target = destination(root, name, moves) if name in inline else name
            path = source(root, target)
            if name in inline:
                wanted = Counter(map(tuple, saved["inline"][name]))
                if wanted - Counter(map(tuple, blocks(path))):
                    errors.append(name)
                continue
            if fingerprint(path) == original:
                continue
        except (OSError, ValueError):
            pass
        errors.append(name)
    return errors


def main(argv=None, root=Path(__file__).resolve().parents[2]):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=("freeze", "check"))
    parser.add_argument("manifest", type=Path, help="JSON congelado antes da migração")
    args = parser.parse_args(argv)
    try:
        if args.action == "freeze":
            freeze(root, args.manifest)
            return 0
        errors = check(root, args.manifest)
        for name in errors:
            print(name, file=sys.stderr)
        return int(bool(errors))
    except (OSError, ValueError, KeyError, TypeError, IndexError) as error:
        print(f"inventário inválido: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
