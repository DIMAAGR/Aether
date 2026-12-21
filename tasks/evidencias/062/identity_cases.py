"""AET-062 3B: reauthentication and Settings-origin checks, without launch.

Builds a second owned installation, retaining the AETP1 fixture from build 91.
Only its own new fixture gets temporary negative-control data.
"""
import json
from pathlib import Path
import sys
import uuid

from installation_cases import (
    WORKSPACE, command, duplicate, fixture, install, list_pending,
    snapshot_installation, Case, run, suite_store,
)

LEGACY_PACKAGE = "org.example.aet062.p6eaf29d661"


def verify_legacy(path, cli):
    directory = WORKSPACE / f"installed-{LEGACY_PACKAGE}"
    assert directory.is_dir() and not directory.is_symlink()
    before = snapshot_installation(directory)
    listed, _ = command(path / "list", [cli, "list", "apps", "--json"])
    rows = [json.loads(line) for line in listed.splitlines()]
    assert len([row for row in rows if row["package"] == LEGACY_PACKAGE
                and row["state"] == "installed-pending-admission"]) == 1
    _, err = command(path / "verify", [cli, "install", "--verify", LEGACY_PACKAGE], 3)
    assert "recibo legado requer migração explícita" in err
    assert snapshot_installation(directory) == before


def reauthenticate(path, cli, package, directory):
    before = snapshot_installation(directory)
    out, _ = command(path / "verify", [cli, "install", "--verify", package])
    assert package in out and "identidade autenticada" in out and "admissão de execução pendente" in out
    assert not (directory / "launcher-v1").exists()
    assert snapshot_installation(directory) == before
    receipt = (directory / "pending-install-v1").read_bytes()
    assert receipt.startswith(b"AETP2 ") and receipt.endswith(b" 10009 v3 native-fresh-r1\n")


def competing_settings(path, cli, package, directory):
    user = directory / "volume/data/system/users/0"
    assert user.is_dir() and not user.is_symlink()
    before = snapshot_installation(directory)
    for name in ("settings_global.xml", "settings_secure.xml.bak", "settings_system.xml.new", "settings_config.xml.fallback"):
        candidate = user / name
        with candidate.open("xb") as marker:
            marker.write(b"owned-negative-control\n")
        candidate.chmod(0o600)
        try:
            _, err = command(path / name, [cli, "install", "--verify", package], 3)
            assert "origem nativa de Settings com tabela ou recuperação concorrente" in err
            assert candidate.read_bytes() == b"owned-negative-control\n"
        finally:
            if candidate.is_file() and not candidate.is_symlink() and candidate.read_bytes() == b"owned-negative-control\n":
                candidate.unlink()
    assert snapshot_installation(directory) == before
    reauthenticate(path / "restored", cli, package, directory)


def verify_refuses_wrong_origin(path, cli, package, directory):
    before = snapshot_installation(directory)
    record = directory / "pending-install-v1"
    original = record.read_bytes()
    invalid = original.replace(b"native-fresh-r1", b"native-fresh-r2")
    assert invalid != original
    try:
        record.write_bytes(invalid)
        command(path / "invalid-origin", [cli, "install", "--verify", package], 3)
        assert record.read_bytes() == invalid
    finally:
        if record.is_file() and not record.is_symlink() and record.read_bytes() == invalid:
            record.write_bytes(original)
    assert snapshot_installation(directory) == before
    reauthenticate(path / "restored", cli, package, directory)


def no_such_package(path, cli, package, directory):
    missing = package + ".missing"
    destination = WORKSPACE / f"installed-{missing}"
    assert not destination.exists() and not destination.is_symlink()
    command(path / "missing", [cli, "install", "--verify", missing], 3)
    command(path / "path-not-package", [cli, "install", "--verify", str(directory)], 3)
    assert not destination.exists() and not destination.is_symlink()


def main():
    cli = Path(sys.argv[1]).resolve(strict=True)
    if sys.argv[2:]:
        raise SystemExit("identity_cases.py <aether>")
    nonce = uuid.uuid4().hex[:10]
    package = f"org.example.aet062.p{nonce}"
    destination = WORKSPACE / f"installed-{package}"
    assert not destination.exists() and not destination.is_symlink()
    directory = suite_store.destination(suite_store.ROOT, "aet-169", nonce)
    prefix = "aet062-identity-"
    fixture_path = directory / (prefix + "fixture")
    source = fixture_path / "signed.apk"
    def case(name, contract, action, needs=()):
        return Case(prefix + name, "AET-062", contract, action, tuple(prefix + need for need in needs))
    plan = [
        [case("legacy", "AETP1 preservado, origem legada não admitida", lambda path: verify_legacy(path, cli))],
        [case("fixture", "Segundo APK próprio assinado", lambda path: fixture(path, package))],
        [case("commit", "Segundo volume com recibo AETP2", lambda path: install(path, cli, source, package, destination), ("fixture",))],
        [case("listing", "Nova identidade parada sem concessão", lambda path: list_pending(path, cli, package, source), ("commit",))],
        [case("verify", "Reautenticação e projeção parcial de Settings", lambda path: reauthenticate(path, cli, package, destination), ("commit",))],
        [case("competing-settings", "Recusa de ABX e recuperação concorrentes", lambda path: competing_settings(path, cli, package, destination), ("verify",))],
        [case("wrong-origin", "Origem alterada recusada e reabertura após restauração", lambda path: verify_refuses_wrong_origin(path, cli, package, destination), ("verify",))],
        [case("missing", "Pacote inexistente ou caminho não são autorização", lambda path: no_such_package(path, cli, package, destination))],
        [case("repeat", "Duplicata preserva identidade", lambda path: duplicate(path, cli, destination, source), ("commit",))],
    ]
    return run(plan, directory, workers=1)


if __name__ == "__main__":
    sys.exit(main())
