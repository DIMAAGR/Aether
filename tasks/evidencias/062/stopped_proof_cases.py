"""AET-062 3D regression over the already installed, stopped fixtures.

No APK creation, launch, or modification to installed state. The physical
identity swap during a current proof is covered by the Rust unit test.
"""
from pathlib import Path
import shutil
import sys
import uuid

from installation_cases import WORKSPACE, Case, command, list_pending, run, snapshot_installation, suite_store
from identity_cases import verify_legacy, reauthenticate
from binding_cases import verify_binding
from preflight_cases import NOTES, OPENCALC, pinned

BASELINE = "org.example.aet062.p8d00e4d37e"
BINDING = "org.example.aet062.ba7ed66860f"
OPTIONAL = "org.example.aet062.lf1ed4e7e8f.optional"


def installed_dir(package):
    directory = WORKSPACE / f"installed-{package}"
    assert directory.is_dir() and not directory.is_symlink()
    return directory


def verify_own(path, cli, package, *, incompatible=False):
    directory = installed_dir(package)
    verify_binding(path, cli, package, directory, incompatible=incompatible)
    list_pending(path / "listing", cli, package, directory / f"{package}.apk")


def verify_catalog(path, cli, package, source):
    pinned(source)
    directory = installed_dir(package)
    before = snapshot_installation(directory)
    if source == NOTES:
        verify_binding(path, cli, package, directory)
    else:
        _, err = command(path / "verify", [cli, "install", "--verify", package], 3)
        assert "identidade autenticada, contratos de vínculo QuickCore incompatíveis: launcher: unknown or duplicate launcher attribute" in err
    assert snapshot_installation(directory) == before
    assert not (directory / "launcher-v1").exists()
    list_pending(path / "listing", cli, package, source)
    pinned(source)


def container_refused(path, cli):
    source = installed_dir(OPTIONAL) / f"{OPTIONAL}.apk"
    directory = path / "fixture.aet"
    directory.mkdir(parents=True)
    shutil.copyfile(source, directory / "base.apk")
    before = snapshot_installation(directory)
    command(path / "check", [cli, "install", "--check", directory], 3)
    command(path / "resolve", [cli, "resolve", directory], 3)
    assert snapshot_installation(directory) == before


def main():
    cli = Path(sys.argv[1]).resolve(strict=True)
    if sys.argv[2:]:
        raise SystemExit("stopped_proof_cases.py <aether>")
    directory = suite_store.destination(suite_store.ROOT, "aet-169", uuid.uuid4().hex[:10])
    prefix = "aet062-stopped-"

    def case(name, contract, action):
        return [Case(prefix + name, "AET-062", contract, action)]

    plan = [
        case("legacy", "AETP1 legado listado, origem não autorizada", lambda path: verify_legacy(path, cli)),
        case("identity", "AETP2 anterior reautenticado sob lease", lambda path: reauthenticate(path, cli, BASELINE, installed_dir(BASELINE))),
        case("binding", "Segundo ambiente próprio e vínculo puro confirmado", lambda path: verify_own(path, cli, BINDING)),
        case("binding-negative", "Vínculo recusado em ambiente próprio", lambda path: verify_own(path, cli, BINDING + ".unsupported", incompatible=True)),
        case("optional", "Bibliotecas ausentes, prova do 94 reaberta", lambda path: verify_own(path, cli, OPTIONAL)),
        case("notes", "Notes pinado com launcher singleTask conferido, ainda inativo", lambda path: verify_catalog(path, cli, "org.fossify.notes", NOTES)),
        case("opencalc", "OpenCalc pinado permanece inativo e launcher recusado", lambda path: verify_catalog(path, cli, "com.darkempire78.opencalculator", OPENCALC)),
        case("container", "Entrada de diretório .aet sem suporte, preservada", lambda path: container_refused(path, cli)),
    ]
    return run(plan, directory, workers=1)


if __name__ == "__main__":
    sys.exit(main())
