"""Pure diagnostics of initial QuickCore binding contracts (AET-062 3C).

The two APKs are owned test fixtures. The unsupported manifest is intentionally
not executable and is never launched: its independent launcher/provider
contracts must be diagnosed from the declarations alone.
"""
from hashlib import sha256
import json
import sys
import uuid
from pathlib import Path

from installation_cases import (
    WORKSPACE, Case, command, install, list_pending, run, sign_batches,
    snapshot_installation, suite_store, unsigned,
)
from identity_cases import reauthenticate

EXISTING_PACKAGE = "org.example.aet062.p8d00e4d37e"


def create_fixture(path, package, *, incompatible=False):
    def edit(manifest):
        manifest = manifest.replace("    <application", '    <uses-permission android:name="android.permission.VIBRATE" />\n    <application', 1)
        if incompatible:
            # Attribute beyond the modeled initial launcher. Two providers are
            # explicitly declared to trigger the independent binding refusal.
            manifest = manifest.replace('android:documentLaunchMode="always"', 'android:documentLaunchMode="always" android:screenOrientation="portrait"')
            manifest = manifest.replace("    </application>", f'''        <provider android:name="{package}.FirstProvider" android:authorities="{package}.first" android:exported="false" />
        <provider android:name="{package}.SecondProvider" android:authorities="{package}.second" android:exported="false" />
    </application>''')
        return manifest
    raw = unsigned(path / "source", package, "1", edit_manifest=edit)
    signed = path / "signed.apk"
    sign_batches(path, ([(raw, signed)],))
    (path / "sha256.json").write_text(json.dumps({p.name: sha256(p.read_bytes()).hexdigest() for p in (raw, signed)}))


def verify_binding(path, cli, package, destination, *, incompatible=False):
    before = snapshot_installation(destination)
    out, err = command(path / "verify", [cli, "install", "--verify", package], 3 if incompatible else 0)
    if incompatible:
        assert "identidade autenticada, contratos de vínculo QuickCore incompatíveis" in err
        assert "provider:" in err and "launcher:" in err
        # VIBRATE is modeled by both permission projections in this product.
        assert "permissões:" not in err
    else:
        assert "identidade autenticada" in out and "pré-requisitos de vínculo conferidos" in out
    assert snapshot_installation(destination) == before
    assert not (destination / "launcher-v1").exists()
    command(path / "resolve", [cli, "resolve", package], 3)


def main():
    cli = Path(sys.argv[1]).resolve(strict=True)
    if sys.argv[2:]:
        raise SystemExit("binding_cases.py <aether>")
    nonce = uuid.uuid4().hex[:10]
    package = f"org.example.aet062.b{nonce}"
    negative = package + ".unsupported"
    directory = suite_store.destination(suite_store.ROOT, "aet-169", nonce)
    prefix = "aet062-binding-"
    def case(name, contract, action, needs=()):
        return Case(prefix + name, "AET-062", contract, action, tuple(prefix + need for need in needs))
    fixture_path = directory / (prefix + "fixture")
    negative_path = directory / (prefix + "negative-fixture")
    installed = WORKSPACE / f"installed-{package}"
    installed_negative = WORKSPACE / f"installed-{negative}"
    assert not installed.exists() and not installed.is_symlink()
    assert not installed_negative.exists() and not installed_negative.is_symlink()
    existing = WORKSPACE / f"installed-{EXISTING_PACKAGE}"
    plan = [
        [case("existing", "Reabertura de identidade AETP2 anterior", lambda path: reauthenticate(path, cli, EXISTING_PACKAGE, existing))],
        [case("fixture", "Fixture própria com permissão ordinária do framework", lambda path: create_fixture(path, package))],
        [case("commit", "Instalação pendente com permissão VIBRATE", lambda path: install(path, cli, fixture_path / "signed.apk", package, installed), ("fixture",))],
        [case("binding", "Vínculo, provider, launcher, compatibilidade e permissão equivalentes", lambda path: verify_binding(path, cli, package, installed), ("commit",))],
        [case("negative-fixture", "Manifesto próprio com contratos de launcher/provider não modelados", lambda path: create_fixture(path, negative, incompatible=True))],
        [case("negative-commit", "Instalação persistente não concede execução mesmo com vínculo incompatível", lambda path: install(path, cli, negative_path / "signed.apk", negative, installed_negative), ("negative-fixture",))],
        [case("negative-binding", "Dois contratos recusados independentemente", lambda path: verify_binding(path, cli, negative, installed_negative, incompatible=True), ("negative-commit",))],
        [case("listing", "A instalação com vínculo incompatível continua pendente", lambda path: list_pending(path, cli, negative, negative_path / "signed.apk"), ("negative-commit",))],
    ]
    return run(plan, directory, workers=1)


if __name__ == "__main__":
    sys.exit(main())
