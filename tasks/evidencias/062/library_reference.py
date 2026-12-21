"""Cold Android-reference observation of the exact own library-case APKs.

Requires the dedicated AVD already running and exclusive. Installs only the
uniquely named, locally generated fixtures. Never starts an Activity.
"""
from hashlib import sha256
import json
from pathlib import Path
import re
import sys
import uuid

from installation_cases import ROOT, SDK, TOOLS, Case, command, run, suite_store
from library_cases import ABSENT
from batch import Blocked

REFERENCE = ROOT / "tests/differential/reference.sh"
PRESENT = "com.android.location.provider"
LABELS = ("optional", "default", "required", "duplicate", "present")


def library_rows(dump, section):
    lines = dump.splitlines()
    matches = [i for i, line in enumerate(lines) if line.strip() == section + ":"]
    if not matches:
        return []
    assert len(matches) == 1, f"seção repetida: {section}"
    start = matches[0]
    indentation = len(lines[start]) - len(lines[start].lstrip())
    result = []
    for line in lines[start + 1:]:
        if not line.strip() or len(line) - len(line.lstrip()) <= indentation:
            break
        result.append(line.strip())
    return result


def observe(path, adb, library_names, source, expected_digest, label):
    assert sha256(source.read_bytes()).hexdigest() == expected_digest
    badging, _ = command(path / "badging", [TOOLS / "aapt2", "dump", "badging", source])
    packages = re.findall(r"^package: name='([^']+)'", badging, flags=re.M)
    assert len(packages) == 1
    package = packages[0]
    assert re.fullmatch(rf"org\.example\.aet062\.l[0-9a-f]{{10}}\.{label}", package)
    command(path / "signature", [TOOLS / "apksigner", "verify", "--print-certs", source])
    expected = [ABSENT, ABSENT + ".second"] if label == "optional" else [ABSENT]
    if label == "present":
        expected = [PRESENT]
        if PRESENT not in library_names:
            raise Blocked(f"biblioteca {PRESENT} ausente na imagem de referência")
    else:
        assert set(expected).isdisjoint(library_names), "biblioteca de teste não está ausente"
    query = [*adb, "shell", "pm", "list", "packages", "-u", "--user", "0", package]
    def installed(stage):
        out, _ = command(path / stage, query)
        return f"package:{package}" in out.splitlines()
    if installed("before"):
        raise Blocked(f"pacote próprio preexistente: {package}")
    required = label in {"default", "required", "duplicate"}
    try:
        out, err = command(path / "install", [*adb, "install", "--no-streaming", source], 1 if required else 0)
        if required:
            assert "INSTALL_FAILED_MISSING_SHARED_LIBRARY" in out + err
            assert not installed("refused")
        else:
            assert "Success" in out.splitlines()
            assert installed("installed")
            dump, _ = command(path / "package", [*adb, "shell", "dumpsys", "package", package])
            assert f"Package [{package}]" in dump
            assert re.search(r"\bversionCode=1\b", dump) and re.search(r"\btargetSdk=35\b", dump)
            user = next(line for line in dump.splitlines() if line.strip().startswith("User 0:"))
            assert "installed=true" in user and "stopped=true" in user
            assert set(expected).issubset(library_rows(dump, "usesOptionalLibraries"))
            files = library_rows(dump, "usesLibraryFiles")
            if label == "optional":
                assert not files, f"classpath adicional inesperado: {files}"
            else:
                assert any(file.endswith("/com.android.location.provider.jar") for file in files), files
    finally:
        if installed("cleanup-before"):
            out, _ = command(path / "uninstall", [*adb, "uninstall", package])
            assert "Success" in out.splitlines()
        assert not installed("cleanup-after")
        assert sha256(source.read_bytes()).hexdigest() == expected_digest


def main():
    if len(sys.argv) != 2:
        raise SystemExit("library_reference.py <lote-aet062-library.../aet062-library-fixture>")
    fixture = Path(sys.argv[1]).resolve(strict=True)
    assert fixture.name == "aet062-library-fixture"
    digests = json.loads((fixture / "sha256.json").read_text())
    nonce = uuid.uuid4().hex[:10]
    directory = suite_store.destination(suite_store.ROOT, "aet-169", nonce)
    reference = {}
    prefix = "aet062-library-reference-"

    def check(path):
        command(path / "reference", [REFERENCE, "check", "--hashes"])
        serial, _ = command(path / "serial", [REFERENCE, "serial"])
        serial = serial.strip()
        assert re.fullmatch(r"emulator-\d+", serial)
        adb = [SDK / "platform-tools/adb", "-s", serial]
        out, _ = command(path / "libraries", [*adb, "shell", "pm", "list", "libraries"])
        names = {line.removeprefix("library:") for line in out.splitlines() if line.startswith("library:")}
        assert names and ABSENT not in names and ABSENT + ".second" not in names
        reference.update(adb=adb, names=names)

    plan = [[Case(prefix + "check", "AET-062", "Referência pinada, inventário de bibliotecas", check)]]
    for label in LABELS:
        source = fixture / f"{label}.apk"
        digest = digests[source.name]
        plan.append([Case(prefix + label, "AET-062", f"Android · biblioteca {label}",
                          lambda path, s=source, d=digest, l=label: observe(path, reference["adb"], reference["names"], s, d, l),
                          (prefix + "check",))])
    return run(plan, directory, workers=1)


if __name__ == "__main__":
    sys.exit(main())
