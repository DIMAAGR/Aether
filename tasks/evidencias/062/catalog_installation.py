"""AET-062: explicit stopped-package installation of two pinned catalog APKs.

No app is executed. An installation or binding refusal is preserved as a
failed case with its original diagnostics; independent candidates continue.
"""
from pathlib import Path
import sys
import uuid

from installation_cases import WORKSPACE, Case, command, install, list_pending, run, suite_store
from preflight_cases import NOTES, OPENCALC, FOSSIFY_SIGNER, OPEN_SIGNER, pinned, digest
from batch import Blocked

CANDIDATES = (
    ("notes", "org.fossify.notes", NOTES, FOSSIFY_SIGNER),
    ("opencalc", "com.darkempire78.opencalculator", OPENCALC, OPEN_SIGNER),
)


def preflight(path, cli, source, package, signer):
    pinned(source)
    out, _ = command(path / "preflight", [cli, "install", "--preflight", source])
    assert f'pacote: "{package}"' in out
    assert f"signer={signer}\n" in out and f"SHA256={digest(source)}" in out
    assert "registro de admissão: pendente" in out and "perfil visual estático: compatível" in out
    pinned(source)


def commit(path, cli, source, package, destination):
    if destination.exists() or destination.is_symlink():
        raise Blocked(f"instalação preexistente de {package}; preservada")
    pinned(source)
    try:
        install(path, cli, source, package, destination)
    finally:
        pinned(source)


def verify(path, cli, package, destination):
    assert destination.is_dir() and not destination.is_symlink()
    out, _ = command(path / "verify", [cli, "install", "--verify", package])
    assert "identidade autenticada" in out and "admissão de execução pendente" in out
    assert not (destination / "launcher-v1").exists()


def main():
    cli = Path(sys.argv[1]).resolve(strict=True)
    labels = [entry[0] for entry in CANDIDATES]
    selection = sys.argv[2:]
    if any(label not in labels for label in selection) or len(set(selection)) != len(selection):
        raise SystemExit("catalog_installation.py <aether> [notes] [opencalc]")
    directory = suite_store.destination(suite_store.ROOT, "aet-169", uuid.uuid4().hex[:10])
    plan = []
    for label, package, source, signer in CANDIDATES:
        if selection and label not in selection:
            continue
        prefix = f"aet062-catalog-{label}-"
        destination = WORKSPACE / f"installed-{package}"
        def case(name, contract, action, needs=()):
            return Case(prefix + name, "AET-062", f"{label} · {contract}", action,
                        tuple(prefix + need for need in needs))
        plan.extend([
            [case("preflight", "Digest, certificado e perfil estático fixados", lambda path, s=source, p=package, k=signer: preflight(path, cli, s, p, k))],
            [case("install", "Instalação inativa sem lançamento", lambda path, s=source, p=package, d=destination: commit(path, cli, s, p, d), ("preflight",))],
            [case("list", "Volume listado pendente, check/resolve recusados", lambda path, p=package, s=source: list_pending(path, cli, p, s), ("install",))],
            [case("verify", "Reautenticação e diagnóstico estático de vínculo", lambda path, p=package, d=destination: verify(path, cli, p, d), ("install",))],
        ])
    return run(plan, directory, workers=1)


if __name__ == "__main__":
    sys.exit(main())
