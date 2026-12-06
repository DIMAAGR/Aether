#!/usr/bin/env python3
"""Identidade dos insumos da build, versão da receita e aliases de checkpoints.

Insumos da build: constantes de build.env, composição do perfil, gerador do
manifesto, sources.lock e a série de patches. Eles nomeiam o diretório dos
checkpoints no Drive. A versão da receita cobre os scripts que só orquestram,
medem ou auditam. Ela é registrada com cada checkpoint e relatório, mas não
invalida saídas. As duas seguem a convenção das receitas anteriores: SHA-256
da listagem `sha256sum`, com caminhos relativos à raiz da receita.
"""
import argparse
import hashlib
import re
import shlex
import sys
from pathlib import Path

RECIPE = Path(__file__).resolve().parent.parent
COLAB = Path("colab")
PATCHES = re.compile(r"000[0-9]-.*\.patch")
ORCHESTRATION = ["colab/colab.sh", "colab/build-apex.sh", "colab/resources.py",
                 "colab/identity.py", "colab/metrics.py", "colab/restore_check.py",
                 "audit-apex.sh"]
RELATIONS = {"same", "prefix", "migrate"}
KINDS = {"sources", "out"}


class ProfileError(ValueError):
    pass


def listing(root, paths):
    lines = []
    for path in paths:
        digest = hashlib.sha256((root / path).read_bytes()).hexdigest()
        lines.append(f"{digest}  {path}\n")
    return "".join(lines)


def digest(text):
    return hashlib.sha256(text.encode()).hexdigest()


def profile_settings(root, profile):
    if not re.fullmatch(r"[a-z][a-z0-9_]*", profile or ""):
        raise ProfileError(f"perfil inválido: {profile!r}")
    path = root / COLAB / "profiles" / f"{profile}.env"
    if not path.is_file():
        known = sorted(p.stem for p in (root / COLAB / "profiles").glob("*.env"))
        raise ProfileError(f"perfil desconhecido: {profile}; disponíveis: {', '.join(known)}")
    settings = {}
    for line in path.read_text().splitlines():
        if line and not line.startswith("#"):
            key, _, value = line.partition("=")
            settings[key] = value
    if settings.get("runtime") not in ("source", "prebuilt"):
        raise ProfileError(f"{path.name}: runtime deve ser source ou prebuilt")
    if not (root / settings.get("manifest", "")).is_file():
        raise ProfileError(f"{path.name}: gerador de manifesto ausente")
    return path, settings


def aliases(root, profile):
    path = root / COLAB / "profiles" / f"{profile}.aliases"
    rows = []
    for line in path.read_text().splitlines() if path.is_file() else []:
        if not line or line.startswith("#"):
            continue
        identity, relation, kinds, origin = line.split()
        if not re.fullmatch(r"[0-9a-f]{64}", identity) or relation not in RELATIONS \
                or not set(kinds.split(",")) <= KINDS:
            raise ProfileError(f"{path.name}: linha inválida: {line}")
        rows.append((identity, relation, kinds, origin))
    return path, rows


def describe(root, profile):
    env, settings = profile_settings(root, profile)
    patches = sorted(p.name for p in root.iterdir() if PATCHES.fullmatch(p.name))
    inputs = [str(COLAB / "build.env"), str(env.relative_to(root)), settings["manifest"],
              "sources.lock", *patches]
    alias_path, rows = aliases(root, profile)
    recipe = ORCHESTRATION + ([str(alias_path.relative_to(root))] if alias_path.is_file() else [])
    inputs_listing, recipe_listing = listing(root, inputs), listing(root, recipe)
    identity = digest(inputs_listing)
    if any(row[0] == identity for row in rows):
        raise ProfileError("um alias repete a identidade do próprio perfil")
    return {
        "perfil": profile,
        "identidade_insumos": identity,
        "versao_receita": digest(recipe_listing),
        "insumos": inputs_listing,
        "receita": recipe_listing,
        "manifesto": settings["manifest"],
        "runtime": settings["runtime"],
        "patches": patches,
        "aliases": rows,
    }


def shell(info):
    quote = shlex.quote
    return "".join([
        f"AETHER_INPUTS_IDENTITY={info['identidade_insumos']}\n",
        f"AETHER_RECIPE_VERSION={info['versao_receita']}\n",
        f"AETHER_INPUTS_LISTING={quote(info['insumos'])}\n",
        f"AETHER_RECIPE_LISTING={quote(info['receita'])}\n",
        f"AETHER_MANIFEST={quote(info['manifesto'])}\n",
        "AETHER_ALIASES=(" + " ".join(quote(" ".join(r)) for r in info["aliases"]) + ")\n",
    ])


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("profile")
    parser.add_argument("--root", type=Path, default=RECIPE)
    options = parser.parse_args(argv)
    try:
        return shell(describe(options.root, options.profile))
    except (ProfileError, OSError) as error:
        parser.exit(2, f"erro: {error}\n")


if __name__ == "__main__":
    sys.stdout.write(main(sys.argv[1:]))
