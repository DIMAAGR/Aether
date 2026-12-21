"""Cold installation tests for the pinned product's Java-library inventory.

All packages are owned test fixtures. No guest app or classloader is started.
"""
from hashlib import sha256
import json
import sys
import uuid
from pathlib import Path

from installation_cases import (
    WORKSPACE, Case, command, install, list_pending, run, sign_batches,
    suite_store, unsigned,
)
from binding_cases import verify_binding

ABSENT = "org.example.aet062.absent.library"
REQUIRED_REFUSAL = f"biblioteca Java obrigatória fora do perfil: {ABSENT}"
REQUIRED_CONTROLS = ("default", "required", "duplicate")
DECLARATIONS = {
    "optional": (
        f'<uses-library android:name="{ABSENT}" android:required="false" />'
        f'<uses-library android:name="{ABSENT}.second" android:required="false" />',
        None,
    ),
    "default": (f'<uses-library android:name="{ABSENT}" />', REQUIRED_REFUSAL),
    "required": (f'<uses-library android:name="{ABSENT}" android:required="true" />', REQUIRED_REFUSAL),
    "present": ('<uses-library android:name="com.android.location.provider" android:required="false" />', 'sem contrato de classloader'),
    "duplicate": (
        f'<uses-library android:name="{ABSENT}" android:required="false" />'
        f'<uses-library android:name="{ABSENT}" android:required="true" />',
        REQUIRED_REFUSAL,
    ),
    "producer": (f'<library android:name="{ABSENT}" />', 'application property, process declaration or library'),
    "property": (
        '<property android:name="org.example.aet062.property" android:value="value" />',
        'application property, process declaration or library',
    ),
}


def fixtures(path, package_prefix):
    pairs = []
    for label, (declarations, _) in DECLARATIONS.items():
        def edit(manifest):
            return manifest.replace("    </application>", f"        {declarations}\n    </application>")
        source = unsigned(path / label, f"{package_prefix}.{label}", "1", edit_manifest=edit)
        pairs.append((source, path / f"{label}.apk"))
    sign_batches(path, (pairs,))
    (path / "sha256.json").write_text(json.dumps({dst.name: sha256(dst.read_bytes()).hexdigest() for _, dst in pairs}))


def refusal(path, cli, source, destination, message):
    assert not destination.exists() and not destination.is_symlink()
    before = sha256(source.read_bytes()).hexdigest()
    out, _ = command(path / "preflight", [cli, "install", "--preflight", source])
    assert f"SHA256={before}" in out and "registro de admissão: pendente" in out
    _, err = command(path / "refused", [cli, "install", "--prepare-stopped", source], 3)
    assert message in err, err
    assert not destination.exists() and not destination.is_symlink()
    assert sha256(source.read_bytes()).hexdigest() == before


def main():
    cli = Path(sys.argv[1]).resolve(strict=True)
    repeat = sys.argv[2:]
    if repeat and (len(repeat) != 2 or repeat[0] != "--repeat-required"):
        raise SystemExit("library_cases.py <aether> [--repeat-required <aet062-library-fixture>]")
    nonce = uuid.uuid4().hex[:10]
    package_prefix = f"org.example.aet062.l{nonce}"
    directory = suite_store.destination(suite_store.ROOT, "aet-169", nonce)
    prefix = "aet062-library-"
    fixture_path = directory / (prefix + "fixture")

    def case(name, contract, action, needs=(), expects=()):
        return Case(prefix + name, "AET-062", contract, action, tuple(prefix + need for need in needs), expects)

    if repeat:
        fixture_path = Path(repeat[1]).resolve(strict=True)
        assert fixture_path.name == prefix + "fixture"
        previous_nonce = fixture_path.parent.name.rsplit("-", 1)[-1]
        assert len(previous_nonce) == 10 and all(c in "0123456789abcdef" for c in previous_nonce)
        digests = json.loads((fixture_path / "sha256.json").read_text())
        plan = []
        for label in REQUIRED_CONTROLS:
            source = fixture_path / f"{label}.apk"
            assert sha256(source.read_bytes()).hexdigest() == digests[source.name]
            destination = WORKSPACE / f"installed-org.example.aet062.l{previous_nonce}.{label}"
            plan.append([case(label, f"Recusa declarativa: {label}",
                              lambda path, s=source, d=destination: refusal(path, cli, s, d, REQUIRED_REFUSAL),
                              expects=("operação fora do perfil",))])
        return run(plan, directory, workers=1)

    plan = [[case("fixture", "Manifests próprios assinados com declarações Java", lambda path: fixtures(path, package_prefix))]]
    for label, (_, refusal_message) in DECLARATIONS.items():
        package = f"{package_prefix}.{label}"
        destination = WORKSPACE / f"installed-{package}"
        source = fixture_path / f"{label}.apk"
        if refusal_message is None:
            plan.extend([
                [case("commit", "Duas bibliotecas opcionais ausentes", lambda path, s=source, p=package, d=destination: install(path, cli, s, p, d), ("fixture",))],
                [case("binding", "Vínculo sem bibliotecas disponíveis", lambda path, p=package, d=destination: verify_binding(path, cli, p, d), ("commit",))],
                [case("listing", "Permanece em admissão pendente", lambda path, p=package, s=source: list_pending(path, cli, p, s), ("commit",))],
            ])
        else:
            expected = ("operação fora do perfil",) if label in REQUIRED_CONTROLS else ()
            plan.append([case(label, f"Recusa declarativa: {label}", lambda path, s=source, d=destination, m=refusal_message: refusal(path, cli, s, d, m), ("fixture",), expected)])
    return run(plan, directory, workers=1)


if __name__ == "__main__":
    sys.exit(main())
