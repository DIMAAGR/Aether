"""Audit Rust compile-time inputs from one staged image. Read blobs by ID without opening path expressions."""
import json
import posixpath
import re
import subprocess
import sys
from collections import Counter

if __package__:
    from . import inventory, migration
else:
    import inventory
    import migration

FROZEN = "tools/architecture/legacy.json"
LEDGER = "docs/research/reconstrucao/indices/consumidores.tsv"
PIN = "39cb97f3b24b4a8d464051051b53abf9fa4620d152e9e99250bc1c6acd15091b"
HEADER = "consumer\tsymbol\tposition\toperation\tscope\tinput\tkind\tsha256\n"


class Staged:
    """Capture index IDs once. Resolve only exact tracked names, never checkout paths."""
    def __init__(self, batch):
        self.batch = batch
        data = subprocess.check_output(["/usr/bin/git", "ls-files", "--stage", "-z"], cwd=migration.ROOT)
        migration.tracked(data)
        self.ids = {}
        for item in data[:-1].split(b"\0"):
            info, name = item.split(b"\t", 1)
            self.ids[name.decode()] = info.split()[1]

    def __iter__(self):
        return iter(self.ids)

    def __contains__(self, key):
        return key in self.ids

    def __getitem__(self, key):
        oid = self.ids[key]
        self.batch.stdin.write(oid + b"\n")
        self.batch.stdin.flush()
        obj, kind, length = self.batch.stdout.readline().split()
        if obj != oid or kind != b"blob":
            raise ValueError("wrong object")
        data = self.batch.stdout.read(int(length))
        if len(data) != int(length) or self.batch.stdout.read(1) != b"\n":
            raise ValueError("truncated object")
        return data


def literal(value):
    raw = re.fullmatch(r'r(#*)"(.*?)"\1', value, re.S)
    if raw:
        return raw[2]
    if value.startswith('"'):
        return json.loads(value)
    raise ValueError("nonliteral dependency")


def targets(words, pairs, pos, origin):
    """Expand literals, manifest-relative concat and the two reviewed list macros."""
    end = pairs[pos]
    args = words[pos + 1:end]
    if args[-1:] == [","]:
        args.pop()
    if len(args) == 1:
        yield literal(args[0])
        return
    if args[:3] != ["concat", "!", "("] or args[-1:] != [")"]:
        raise ValueError(f"dynamic include in {origin}")
    parts = args[3:-1]
    chunks = []
    while parts:
        if parts[:3] == ["env", "!", "("] and parts[4:5] == [")"]:
            chunks.append({'"OUT_DIR"': "<OUT_DIR>", '"CARGO_MANIFEST_DIR"': "<MANIFEST>"}[parts[3]])
            parts = parts[5:]
        elif parts[:2] == ["$", "name"]:
            chunks.append("$name")
            parts = parts[2:]
        else:
            chunks.append(literal(parts.pop(0)))
        if parts and parts.pop(0) != ",":
            raise ValueError(f"invalid concat in {origin}")
    path = "".join(chunks)
    if "$name" not in path:
        yield path
        return
    yield from template(words, pairs, origin, path)


def template(words, pairs, origin, path):
    macro = {"interfaces/studio/src/assets.rs": "icons",
             "src/core/app/activity/session/assets.rs": "asset"}.get(origin)
    if not macro:
        raise ValueError(f"unknown template in {origin}")
    count = 0
    for i, word in enumerate(words):
        if word != macro or words[i+1:i+3] != ["!", "("]:
            continue
        values = words[i+3:pairs[i+2]]
        if macro == "asset":
            values = values[:1]
        for value in values:
            if value != ",":
                count += 1
                yield path.replace("$name", literal(value))
    if not count:
        raise ValueError(f"template without calls in {origin}")


def resolve(origin, target, files):
    if not target or target.startswith("/") or re.search(r'[\x00-\x1f\\]', target):
        raise ValueError(f"invalid dependency in {origin}")
    parent = posixpath.dirname(origin)
    if target.startswith("<MANIFEST>/"):
        target = target.removeprefix("<MANIFEST>/")
        while posixpath.join(parent, "Cargo.toml") not in files:
            if not parent:
                raise ValueError(f"unknown manifest for {origin}")
            parent = posixpath.dirname(parent)
    elif target.startswith("<OUT_DIR>/"):
        parent = ""
    path = posixpath.normpath(posixpath.join(parent, target))
    return migration.path(path)


def owner(head):
    names = [head[j+1] for j, token in enumerate(head[:-1])
             if token in ("fn", "mod", "const", "static") and head[j+1].isidentifier()
             and (not j or head[j-1] != "'")]
    label = names[-1] if names else ""
    if not label and "impl" in head:
        label = "".join(head[head.index("impl")+1:])
    if not label and "macro_rules" in head:
        label = head[head.index("macro_rules")+2]
    return label


def sites(origin, data):
    if b"include" not in data and b"path" not in data:
        return
    words = [match[0] for match in inventory.tokens(data.decode())]
    pairs, stack = {}, []
    for i, w in enumerate(words):
        if w in ("[", "{", "("):
            stack.append(i)
        if w in ("]", "}", ")"):
            start = stack.pop()
            if words[start] != {"]": "[", ")": "(", "}": "{"}[w]:
                raise ValueError(f"unbalanced tokens in {origin}")
            pairs[start] = i
    if stack:
        raise ValueError(f"unbalanced tokens in {origin}")
    # Labels follow lexical owners, independent of source lines and unrelated items.
    frames = []
    first = 0
    nested = 0
    for i, w in enumerate(words):
        if w in ("[", "("):
            nested += 1
        elif w in ("]", ")"):
            nested -= 1
        if w == ";" and nested:
            continue  # [u8; N] is part of the signature, not the end of its item.
        if w == "#" and words[i:i+3] == ["#", "[", "cfg_attr"]:
            args = words[i+3:pairs[i+1]]
            if any(args[j:j+2] == ["path", "="] for j in range(len(args))):
                raise ValueError(f"conditional path requires review in {origin}")
        if w in ("}", ";"):
            if w == "}":
                frames.pop()
            first = i + 1
            continue
        include = w in ("include", "include_bytes", "include_str") and words[i+1:i+2] == ["!"]
        module = w == "#" and words[i:i+4] == ["#", "[", "path", "="]
        if not include and not module and w != "{":
            continue
        head = words[first:i]
        operation = w
        if module:
            end = pairs[i+1]
            if end != i+5:
                raise ValueError(f"unknown path form in {origin}")
            j = words.index("mod", end)
            if any(word in ("{", ";", "}") for word in words[end:j]):
                raise ValueError(f"path without mod in {origin}")
            head = words[first:j+2]
            operation = "path-dir" if words[j+2] == "{" else "path"
        label = owner(head)
        test = any(head[k:k+4] == ["#", "[", "test", "]"] or
                   head[k:k+7] == ["#", "[", "cfg", "(", "test", ")", "]"]
                   for k, word in enumerate(head) if word == "#")
        if w == "{":
            frames.append((label, test))
            first = i+1
            continue
        symbol = "::".join(filter(None, [name for name, _ in frames] + [label])) or "<module>"
        scope = "cfg(test)" if test or any(flag for _, flag in frames) else (
            "test-file" if "tests" in origin.split("/") or origin.endswith("/tests.rs") else "source")
        if module:
            yield symbol, operation, scope, literal(words[i+4])
        else:
            for target in targets(words, pairs, i+2, origin):
                yield symbol, operation, scope, target


def links(files, manifest):
    inline = set(manifest["inline"])
    protected = manifest["files"].keys() - inline
    hashes = {}
    for name in sorted(files):
        if not name.endswith(".rs"):
            continue
        ordinal = Counter()
        for symbol, op, scope, raw in sites(name, files[name]):
            target = resolve(name, raw, files)
            ordinal[symbol] += 1
            if target.startswith("<OUT_DIR>/"):
                kind = "generated"
            elif op == "path-dir" and any(p.startswith(target+"/") for p in files):
                kind = "directory"
            elif target not in files:
                kind = "missing"
            else:
                kind = "frozen" if target in protected else "inline" if target in inline else "mutable"
                if target not in hashes:
                    hashes[target] = inventory.digest(files[target])
            yield (name, symbol, str(ordinal[symbol]), op, scope, target, kind, hashes.get(target, "-"))


def snapshot(files):
    rows = links(files, json.loads(files[FROZEN]))
    return (HEADER + "".join("\t".join(row) + "\n" for row in rows)).encode()


def check(files):
    manifest = json.loads(files[FROZEN])
    frozen = manifest["files"].keys() - manifest["inline"].keys()
    saved = files[LEDGER].decode().splitlines(keepends=True)
    if not saved or saved[0] != HEADER:
        raise ValueError("invalid ledger header")
    expected = Counter()
    errors = []
    for line in saved[1:]:
        row = tuple(line.rstrip("\n").split("\t"))
        if len(row) != 8 or not line.endswith("\n"):
            raise ValueError("invalid ledger row")
        if row[5] in frozen or row[6] == "frozen":
            expected[row] += 1
    actual = Counter()
    for row in links(files, manifest):
        if row[5] in frozen:
            actual[row] += 1
            original = manifest["files"][row[5]][0]
            if row[7] != original and (
                row[5] not in files or inventory.reference_digest(row[5], files[row[5]]) != original
            ):
                errors.append(f"legacy hash mismatch {row[5]}")
    for label, delta in (("missing", expected - actual), ("unexpected", actual - expected)):
        for row, count in delta.items():
            errors.append(f"{label} x{count} " + "\t".join(row))
    return errors


def main(args):
    if args not in (["snapshot"], ["check"]):
        print("usage: consumers.py snapshot|check", file=sys.stderr)
        return 2
    try:
        with subprocess.Popen(["/usr/bin/git", "--no-replace-objects", "cat-file", "--batch"],
                              cwd=migration.ROOT, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as batch:
            files = Staged(batch)
            # The approved manifest is immutable. It cannot authorize its own replacement.
            if inventory.digest(files[FROZEN]) != PIN:
                raise ValueError("unverified legacy manifest")
            if args == ["snapshot"]:
                sys.stdout.buffer.write(snapshot(files))
            else:
                errors = check(files)
                for error in errors:
                    print(error, file=sys.stderr)
                if errors:
                    return 1
        return 0 if batch.returncode == 0 else 2
    except (OSError, ValueError, KeyError, IndexError, TypeError, subprocess.SubprocessError) as exc:
        print("invalid consumer evidence:", exc, file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
