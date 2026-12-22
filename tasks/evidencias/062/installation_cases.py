"""Non-visual installation controls for AET-062, after integrated build.

Creates its own package and temporary test signers. No guest app is launched.
The installation is unique to this run and left available for later inspection.
"""
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import uuid
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tests/support"))
from batch import Case, run
import suite_store

FIXTURE = ROOT / "tests/fixtures/visual-probes"
WORKSPACE = ROOT / "target/differential"
SDK = Path(os.environ.get("ANDROID_HOME", Path.home() / "Library/Android/sdk"))
TOOLS = SDK / "build-tools/36.1.0"
PLATFORM = SDK / "platforms/android-35/android.jar"


def command(path, argv, expected=0, *, env=None):
    path.mkdir(parents=True)
    args = [str(value) for value in argv]
    (path / "argv.json").write_text(json.dumps(args))
    with (path / "stdout.log").open("wb") as stdout, (path / "stderr.log").open("wb") as stderr:
        result = subprocess.run(args, cwd=ROOT, stdout=stdout, stderr=stderr, env=env, timeout=90)
    (path / "exit.txt").write_text(str(result.returncode) + "\n")
    assert result.returncode == expected, f"{args[0]}: esperado {expected}, observado {result.returncode}"
    return (path / "stdout.log").read_text(), (path / "stderr.log").read_text()


def unsigned(path, package, version, *, edit_manifest=None):
    path.mkdir(parents=True)
    manifest = path / "AndroidManifest.xml"
    template = ((FIXTURE / "AndroidManifest.xml.in").read_text()
                .replace("@PACKAGE@", package)
                .replace("@LABEL@", "Installation Probe")
                .replace("@ACTIVITY@", "HelloActivity"))
    manifest.write_text(edit_manifest(template) if edit_manifest else template)
    base = path / "base.apk"
    command(path / "aapt2", [TOOLS / "aapt2", "link", "-I", PLATFORM, "--manifest", manifest,
                              "--min-sdk-version", "35", "--target-sdk-version", "35",
                              "--version-code", version, "--version-name", version, "-o", base])
    classes, dex = path / "classes", path / "dex"
    classes.mkdir()
    dex.mkdir()
    source = FIXTURE / "src/dev/aether/visualprobes/HelloActivity.java"
    command(path / "javac", ["/usr/bin/javac", "--release", "11", "-cp", PLATFORM, "-d", classes, source])
    command(path / "d8", [TOOLS / "d8", "--release", "--min-api", "35", "--lib", PLATFORM,
                          "--output", dex, classes / "dev/aether/visualprobes/HelloActivity.class"])
    with ZipFile(base, "a") as archive:
        archive.write(dex / "classes.dex", "classes.dex")
    output = path / "unsigned.apk"
    command(path / "zipalign", [TOOLS / "zipalign", "-f", "-P", "16", "4", base, output])
    return output


def sign_batches(path, groups):
    # Credential and key material are disposable, never stored in the batch.
    # Test password is public and the key has no authority outside this fixture.
    with tempfile.TemporaryDirectory(prefix="aether-aet062-sign-") as scratch:
        scratch = Path(scratch)
        for count, filenames in enumerate(groups):
            key = scratch / f"signer-{count}.p12"
            password = scratch / "password"
            password.write_text("aet062-disposable-test-key\n")
            password.chmod(0o600)
            command(path / f"keytool-{count}", ["/usr/bin/keytool", "-genkeypair", "-keystore", key,
                                                "-storetype", "PKCS12", "-storepass:file", password,
                                                "-alias", "probe", "-keyalg", "EC", "-groupname", "secp384r1",
                                                "-validity", "365", "-dname", "CN=Aether AET-062 Test"])
            for source, dest in filenames:
                command(path / f"sign-{dest.stem}", [TOOLS / "apksigner", "sign", "--ks", key,
                        "--ks-pass", f"file:{password}", "--ks-key-alias", "probe",
                        "--v1-signing-enabled", "false", "--v2-signing-enabled", "true",
                        "--v3-signing-enabled", "true", "--v4-signing-enabled", "false",
                        "--min-sdk-version", "35", "--out", dest, source])


def fixture(path, package):
    original = unsigned(path / "version-one", package, "1")
    update = unsigned(path / "version-two", package, "2")
    outputs = [path / name for name in ("signed.apk", "update.apk", "different-signer.apk")]
    sign_batches(path, ([(original, outputs[0]), (update, outputs[1])], [(original, outputs[2])]))
    (path / "sha256.json").write_text(json.dumps({p.name: sha256(p.read_bytes()).hexdigest() for p in [original, *outputs]}))


def install(path, cli, source, package, destination):
    assert not destination.exists() and not destination.is_symlink()
    before = sha256(source.read_bytes()).hexdigest()
    preflight, _ = command(path / "preflight", [cli, "install", "--preflight", source])
    assert f"SHA256={before}" in preflight and "registro de admissão: pendente" in preflight
    command(path / "install", [cli, "install", "--prepare-stopped", source])
    assert destination.is_dir() and not destination.is_symlink()
    assert not (destination / "launcher-v1").exists()
    assert sha256(source.read_bytes()).hexdigest() == before
    base = list((destination / "volume/data/app").glob(f"~~*/{package}-*/base.apk"))
    assert len(base) == 1 and sha256(base[0].read_bytes()).hexdigest() == before
    assert (destination / f"volume/data/data/{package}").is_dir()
    assert (destination / f"volume/data/user_de/0/{package}").is_dir()
    assert (destination / "identity").read_bytes() == (destination / "volume/identity").read_bytes()


def list_pending(path, cli, package, source):
    stdout, _ = command(path / "list", [cli, "list", "apps", "--json"])
    records = [json.loads(line) for line in stdout.splitlines()]
    rows = [row for row in records if row["package"] == package]
    assert len(rows) == 1
    assert rows[0]["state"] == "installed-pending-admission"
    assert rows[0]["sha256"] == sha256(source.read_bytes()).hexdigest()
    command(path / "resolve", [cli, "resolve", package], 3)
    command(path / "check", [cli, "install", "--check", source], 3)


def snapshot_installation(directory):
    return {p.relative_to(directory).as_posix(): sha256(p.read_bytes()).hexdigest()
            for p in directory.rglob("*") if p.is_file() and not p.is_symlink()}


def duplicate(path, cli, directory, source):
    before = snapshot_installation(directory)
    command(path / "duplicate", [cli, "install", "--prepare-stopped", source], 3)
    assert before == snapshot_installation(directory)


def refusal_controls(path, cli, fixture_path, destination):
    source = fixture_path / "signed.apk"
    assert not destination.exists()
    command(path / "unsigned", [cli, "install", "--yes", fixture_path / "version-one/unsigned.apk"], 3)
    assert not destination.exists()
    path.mkdir(parents=True, exist_ok=True)
    damaged = path / "damaged.apk"
    data = bytearray(source.read_bytes())
    with ZipFile(source) as archive:
        first = archive.infolist()[0]
    data[first.header_offset + 10] ^= 1
    damaged.write_bytes(data)
    command(path / "damaged", [cli, "install", "--yes", damaged], 3)
    assert not destination.exists()
    unavailable = dict(os.environ, ANDROID_HOME=str(path / "sdk-ausente"))
    command(path / "missing-sdk", [cli, "install", "--prepare-stopped", source], 3, env=unavailable)
    assert not destination.exists()
    # A symlink is created only at a unique new installation name and must
    # remain untouched. Its private target has no preexisting data.
    sentinel = path / "sentinel"
    sentinel.mkdir()
    marker = sentinel / "marker"
    marker.write_bytes(b"preservar\n")
    destination.symlink_to(sentinel, target_is_directory=True)
    try:
        command(path / "destination-symlink", [cli, "install", "--prepare-stopped", source], 3)
        assert destination.is_symlink() and destination.resolve() == sentinel
        assert list(sentinel.iterdir()) == [marker] and marker.read_bytes() == b"preservar\n"
    finally:
        if destination.is_symlink() and destination.resolve() == sentinel:
            destination.unlink()


def main():
    cli = Path(sys.argv[1]).resolve(strict=True)
    if sys.argv[2:]:
        raise SystemExit("installation_cases.py <aether>")
    nonce = uuid.uuid4().hex[:10]
    package = f"org.example.aet062.p{nonce}"
    destination = WORKSPACE / f"installed-{package}"
    assert not destination.exists() and not destination.is_symlink()
    directory = suite_store.destination(suite_store.ROOT, "aet-169", nonce)
    prefix = "aet062-install-"
    fixture_path = directory / (prefix + "fixture")
    source = fixture_path / "signed.apk"
    def case(name, contract, action, needs=()):
        return Case(prefix + name, "AET-062", contract, action, tuple(prefix + need for need in needs))
    plan = [
        [case("fixture", "Dois signatários próprios, versões 1 e 2", lambda path: fixture(path, package))],
        [case("refusals", "Sem assinatura, alteração, SDK e destino inválido", lambda path: refusal_controls(path, cli, fixture_path, destination), ("fixture",))],
        [case("commit", "Instalação comprometida e código/CE/DE/volume vinculados", lambda path: install(path, cli, source, package, destination), ("fixture", "refusals"))],
        [case("listing", "Lista e admissão pendente sem conexão de sessão", lambda path: list_pending(path, cli, package, source), ("commit",))],
        [case("repeat", "Mesmo digest sem regravar instalação", lambda path: duplicate(path, cli, destination, source), ("commit",))],
        [case("update", "Atualização não implementada", lambda path: duplicate(path, cli, destination, fixture_path / "update.apk"), ("commit",))],
        [case("signer-conflict", "Mesmo pacote, outro signatário", lambda path: duplicate(path, cli, destination, fixture_path / "different-signer.apk"), ("commit",))],
    ]
    return run(plan, directory, workers=1)


if __name__ == "__main__":
    sys.exit(main())
