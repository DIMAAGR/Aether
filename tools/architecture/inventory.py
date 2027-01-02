"""Hold the pre-campaign oracles fixed for AET-242 and later migration checks.

Only the historical inventory defines scope. Walking the checkout instead would
silently bless a deleted case or mistake a new TDD fixture for legacy material.
"""
import argparse
import csv
import hashlib
import json
import os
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


# The archived files and the live consumer ledger retain their own raw hashes.
# Reverse the complete relocation only for comparison with the original input.
_RUNTIME_INPUTS = {
    "tests/differential/m03.rs": {"media": 2, "ndk": 1, "modules": 1, "store": 4},
    "tests/differential/single_owner.py": {"runtime": 2, "window-manager": 1},
    "tests/differential/soundpool-assets.py": {"aosp-profile": 1},
    "tests/differential/vold-closure.py": {"store": 1},
    "tests/fixtures/system-server/local_codecs.py": {"media": 1, "window-manager": 1},
    "tests/support/profile_digest.rs": {"store": 1},
}


def reference_digest(name, data):
    previous = {"runtime": "android-runtime", "modules": "m07-modules", "store": "store"}
    for folder, count in _RUNTIME_INPUTS.get(name, {}).items():
        current = f"essentials/android/{folder}".encode()
        if data.count(current) != count:
            raise ValueError(f"incomplete runtime relocation in {name}")
        legacy = previous.get(folder, "m05-" + folder)
        data = data.replace(current, f"target/{legacy}".encode())
    return digest(data)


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


# Only these external declarations have a reviewed AET-248 route. The
# migration table describes physical work, not a Rust name or permission to
# substitute an arbitrary source for an oracle.
ACTIVITY = "src/core/app/activity/"
ACTIVITY_ROOT = "src/core/app/activity.rs"
ACTIVITY_FILES = tuple(ACTIVITY + name for name in (
    "mod.rs", "bootstrap.rs", "provision.rs", "session/mod.rs",
    "session/adapter.rs", "session/collection.rs", "session/assets.rs"))
BINDER = ACTIVITY + "binder_domain/"
DIRECT = ACTIVITY + "direct_domain.rs"
BINDER_ROUTES = {
    ACTIVITY + old + ".rs": tuple(BINDER + target for target in targets)
    for old, targets in {
        "binder_domain": ("mod.rs", "participants.rs", "broker.rs"),
        "artd": ("artd.rs",),
        "binder_grants": ("grants.rs",),
        "binder_services": ("services.rs",),
        "child_sample": ("child_sample.rs",),
        "installer": ("installer.rs",),
        "managed": ("managed.rs",),
        "direct_domain": ("direct/mod.rs", "direct/participants.rs"),
    }.items()
}
PRESENTER = BINDER + "direct/presenter/"
PRESENTER_CHILDREN = ("command", "orders", "window")
DISPLAY_ROUTES = {
    ACTIVITY + "angle.rs": (BINDER + "direct/angle.rs",),
    ACTIVITY + "presenter.rs": tuple(PRESENTER + name + ".rs"
                                    for name in ("mod", *PRESENTER_CHILDREN)),
}
BINDER_ORIGINS = BINDER_ROUTES.keys() | DISPLAY_ROUTES.keys()


def declarations(path, required, *, suite=False, ancestor=False, free_test=None):
    """Recognize only the reviewed spelling, modulo comments and whitespace.

    An external module must be an item in the declaring file, never an
    occurrence inside a literal, conditional wrapper or macro argument.
    Check the whole header so an extra cfg cannot hide a historical suite.
    """
    if suite:
        required = (*required, "#[cfg(test)] mod tests {")
    headers = [tuple(m[0] for m in tokens(header)) for header in required]
    expected = {header[-2]: header for header in headers}
    words = [m[0] for m in tokens(path.read_text(encoding="utf-8"))]
    seen = set()
    start = 0
    stack = []
    closing = {"{": "}", "(": ")", "[": "]"}
    for i, word in enumerate(words):
        if word in ("#", "include", "macro_rules") and words[i + 1:i + 2] == ["!"]:
            raise ValueError(path)
        if suite and word == "#" and words[i + 1:i + 4] == ["[", "test", "]"] and stack != ["}"]:
            # Presenter has exactly one historical test at the module root.
            # No extra attribute or wrapper may hide it from libtest. The
            # manifest still checks the full body and module context.
            if stack or i != start or not free_test or words[i + 4:i + 7] != ["fn", free_test, "("]:
                raise ValueError(path)
            free_test = None
        if word == "mod":
            name, end = words[i + 1:i + 3]
            if name == "r" and end == "#":
                raise ValueError(path)
            if name in expected:
                if stack or name in seen or tuple(words[start:i + 3]) != expected[name]:
                    raise ValueError(path)
                seen.add(name)
            elif end == ";" and (not ancestor or "path" in words[start:i]):
                raise ValueError(path)
        if word in closing:
            stack.append(closing[word])
        elif word in (")", "]", "}"):
            if not stack or stack.pop() != word:
                raise ValueError(path)
        if not stack and word in (";", "}"):
            start = i + 1
    if stack or seen != expected.keys() or free_test:
        raise ValueError(path)


def present(path):
    return path.is_symlink() or path.exists()


def require_routes(plan, routes, task="AET-248"):
    # Also reject aliases from unrelated rows on case-insensitive volumes.
    seen = set()
    reserved = {name.casefold() for group in routes.values() for name in group}
    for row in plan:
        old = row["origem"]
        targets = tuple(row["destinos"].split(","))
        if old not in routes:
            if (os.path.normpath(old).casefold() in routes
                    or any(os.path.normpath(name).casefold() in reserved for name in targets)):
                raise ValueError(old)
            continue
        if (old in seen or targets != routes[old]
                or row.get("tarefa") != task or row.get("decisão") != "redistribuir"):
            raise ValueError(old)
        seen.add(old)
    if seen != routes.keys():
        raise ValueError(routes.keys() - seen)


def activity_target(root, plan, suite):
    """Binder and the inline root tests must follow the same declaration."""
    name = ACTIVITY_ROOT
    if present(root / ACTIVITY_FILES[0]):
        require_routes(plan, {ACTIVITY_ROOT: ACTIVITY_FILES})
        name = ACTIVITY_FILES[0]
    ancestors = {
        "src/lib.rs": "mod core;",
        "src/core/mod.rs": "pub(crate) mod app;",
        "src/core/app/mod.rs": '#[cfg(feature="keystore")] pub mod activity;',
        name: "mod binder_domain;",
    }
    for path, header in ancestors.items():
        unique_module(root, path)
        declarations(source(root, path), [header], ancestor=True, suite=suite and path == name)
    return name


def unique_module(root, name):
    alternate = (name.removesuffix("/mod.rs") + ".rs" if name.endswith("/mod.rs")
                 else name.removesuffix(".rs") + "/mod.rs")
    if present(root / alternate):
        raise ValueError(alternate)


def binder_targets(root, plan):
    """Resolve one coherent snapshot, never independent per-row guesses."""
    destinations = {target for group in BINDER_ROUTES.values() for target in group}
    display = {target for group in DISPLAY_ROUTES.values() for target in group}
    # A nested transfer cannot precede its parent. A dangling link must
    # enter validation too, even though it cannot be opened as a source.
    for name in display | DISPLAY_ROUTES.keys():
        unique_module(root, name)
    transferred = any(present(root / name) for name in display)
    if not any(present(root / name) for name in destinations):
        # Keep the pre-migration contract. A new table row alone cannot
        # authorize a different facade for a missing historical module.
        if transferred:
            raise ValueError(PRESENTER)
        return {name: name for name in BINDER_ORIGINS}
    require_routes(plan, BINDER_ROUTES)

    # Direct can be transferred independently after its parent. In either
    # state forbid competing Rust default candidates and stale originals.
    partial = present(root / DIRECT)
    targets = {old: group[0] for old, group in BINDER_ROUTES.items()}
    if partial:
        targets[DIRECT] = DIRECT
        destinations.difference_update(BINDER_ROUTES[DIRECT])
    if transferred:
        if partial or any(present(root / name) for name in DISPLAY_ROUTES):
            raise ValueError(PRESENTER)
        require_routes(plan, DISPLAY_ROUTES, task="AET-250")
        destinations.update(display)
        targets.update({old: paths[0] for old, paths in DISPLAY_ROUTES.items()})
    obsolete = BINDER_ROUTES.keys() - set(targets.values())
    if partial:
        obsolete.update(BINDER_ROUTES[DIRECT])
    for name in obsolete:
        if present(root / name):
            raise ValueError(name)

    active = destinations | set(targets.values())
    for name in active - display:
        unique_module(root, name)
    if partial and present(root / (BINDER + "direct.rs")):
        raise ValueError(DIRECT)

    for sibling in ("broker_trace", "broker_layout"):
        source(root, ACTIVITY + sibling + ".rs")
    declarations(source(root, ACTIVITY + "session_broker.rs"), ['#[path="broker_trace.rs"] mod trace;'])
    direct = "pub(super) mod direct;"
    parent = ["mod artd;", "pub(super) mod child_sample;", "mod installer;", "mod managed;",
              "mod grants;", "mod services;", "mod participants;", "mod broker;",
              '#[path="../broker_layout.rs"] mod layout;', '#[path="../session_broker.rs"] mod session;',
              '#[path="../direct_domain.rs"] ' + direct if partial else direct]
    if transferred:
        children = ["mod angle;", "pub(in super::super) mod presenter;"]
    else:
        for old in DISPLAY_ROUTES:
            source(root, old)
            targets[old] = old
        prefix = "" if partial else "../../"
        children = [f'#[path="{prefix}angle.rs"] mod angle;',
                    f'#[path="{prefix}presenter.rs"] pub(in super::super) mod presenter;']
    if not partial:
        children.append("mod participants;")
    modules = {BINDER + "mod.rs": parent, targets[DIRECT]: children}
    if transferred:
        modules[PRESENTER + "mod.rs"] = [f"mod {child};" for child in PRESENTER_CHILDREN]
    for name in active:
        declarations(source(root, name), modules.get(name, ()),
                     suite=name in targets.values() and name != BINDER + "child_sample.rs",
                     free_test="launcher_requests_are_whole_and_known"
                     if name == PRESENTER + "mod.rs" else None)
    return targets


def destination(root, name, moves):
    # Moving a Rust file to its own facade preserves the module identity.
    # Other destinations need a separate libtest identity proof.
    facade = str(Path(name).with_suffix("") / "mod.rs")
    if not (root / name).exists() and facade in moves.get(name, []):
        return facade
    return name


SIGNING_CASE = "apk_sig_block_from_file_bounds_and_rejects_invalid"
SIGNING_ORIGIN = (SIGNING_CASE, "2ce9a6c0fc5afed771e7437e6cf990cf70106e801b26f67fbf837b46f69a3852")


def signing_transfer(root):
    """AET-241 ZIP6 moved one inline case, retaining both negative controls."""
    folder = "src/subsystems/android/package/settings/signing/"
    try:
        declarations(source(root, folder + "mod.rs"), ['#[cfg(feature = "keystore")] mod file;'],
                     ancestor=True)
        cases = [row for row in blocks(source(root, folder + "file.rs")) if row[0] == SIGNING_CASE]
        return cases == [[SIGNING_CASE, "ca47fb14fa3b304760b303f24f80f77a3637ac76f9dca8c1bb59411b654c314f"]]
    except (OSError, ValueError):
        return False


def check(root, output):
    saved = json.loads(output.read_bytes())
    expected, inline = baseline(root)
    shas = {k: v[0] for k, v in saved["files"].items()}
    if shas != expected or saved["inline"].keys() != inline.keys():
        raise ValueError("inventário divergente")
    for name, names in inline.items():
        require_names(name, saved["inline"][name], names)
    migrations = root / "docs/research/reconstrucao/indices/migracao.tsv"
    plan = rows(migrations) if migrations.exists() else []
    moves = {r["origem"]: r["destinos"].split(",") for r in plan}
    resolved = {}
    has_binder = not inline.keys().isdisjoint(BINDER_ORIGINS)
    if ACTIVITY_ROOT in inline or has_binder:
        try:
            resolved[ACTIVITY_ROOT] = activity_target(root, plan, ACTIVITY_ROOT in inline)
            if has_binder:
                resolved.update(binder_targets(root, plan))
        except (OSError, ValueError):
            # Reject the group but still report unrelated regressions.
            pass
    errors = []
    for name, original in saved["files"].items():
        try:
            if (name == ACTIVITY_ROOT or name in BINDER_ORIGINS) and name in inline:
                if name not in resolved:
                    raise ValueError(name)
                target = resolved[name]
            else:
                target = destination(root, name, moves) if name in inline else name
            path = source(root, target)
            if name in inline:
                wanted = Counter(map(tuple, saved["inline"][name]))
                actual = Counter(map(tuple, blocks(path)))
                if name == "src/shared/codecs/zip/mod.rs" and SIGNING_ORIGIN in wanted:
                    if actual[SIGNING_ORIGIN] or not signing_transfer(root):
                        errors.append(name)
                        continue
                    wanted[SIGNING_ORIGIN] -= 1
                if wanted - actual:
                    errors.append(name)
                continue
            if fingerprint(path) == original:
                continue
            if name in _RUNTIME_INPUTS and [reference_digest(name, path.read_bytes()),
                                           bool(path.stat().st_mode & 0o111)] == original:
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
