"""Static AET-062 controls. Only install --preflight and install --check."""
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import uuid
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tests/support"))
from batch import Case, run
import suite_store

COUNTER = ROOT / "target/differential/installed-dev.aether.probes.counter/counter.apk"
CALCULATOR = ROOT / "target/differential/installed-org.fossify.math/org.fossify.math.apk"
NOTES = ROOT / "target/compat/org.fossify.notes.apk"
OPENCALC = ROOT / "target/compat/com.darkempire78.opencalculator.apk"
MUSIC = ROOT / "target/compat/Music.apk"
UNSIGNED = ROOT / "tests/fixtures/visual-probes/build/counter-unsigned.apk"
PINS = {
    COUNTER: "def671541c46fe49423b367629d5bdac4c0afd84ed938f7c4b974d2d4dd70ab9",
    CALCULATOR: "7c5443c22d6d62c67dfe80df33ea9161ff0fa440f92590bcb45d7008b57613ed",
    NOTES: "5a56e0e39cc488e1f3b947d3801006d3b7450ec73c67f03195c64c5fd3b6bced",
    OPENCALC: "2642613868a8a80f0ce963a4863bc153e7281b97b3bbdf36ca92a99dded7134a",
    MUSIC: "1ae9e773f239e56eb26b254228cd1886e070699a42a30baf7ea76c23f7117b7a",
    UNSIGNED: "d4052865a2f661a1900cc35c393cab40591fa29660646ecc25f87dd0010aa30f",
}
FIXTURE_SIGNER = "e057dfe6880e2d0751a8fe9a15d7a5f30c7ee5371d1ef8396a41bcde84699e15"
FOSSIFY_SIGNER = "affdb124d3f4720c2f98dbca9eacba0514fba4306e20a2786c861c3c0d6ff292"
OPEN_SIGNER = "8c665588447d26aeb150e7f3fdc8417c0f44bfe30bc165dafd4c6176055dc54d"
MUSIC_SIGNER = "a40da80a59d170caa950cf15c18c454d47a39b26989d8b640ecd745ba71bf5dc"


def digest(apk):
    return sha256(apk.read_bytes()).hexdigest()


def pinned(apk):
    assert digest(apk) == PINS[apk], f"fixture divergente: {apk.name}"


def attempt(path, cli, flag, apk, expected, *, env=None):
    assert flag in ("--preflight", "--check")
    path.mkdir(parents=True)
    command = [str(cli), "install", flag, str(apk)]
    (path / "argv.json").write_text(json.dumps(command))
    with (path / "stdout.log").open("wb") as out, (path / "stderr.log").open("wb") as err:
        observed = subprocess.run(command, cwd=ROOT, stdout=out, stderr=err, env=env, timeout=60).returncode
    (path / "exit.txt").write_text(f"{observed}\n")
    assert observed == expected, f"{flag}: esperado {expected}, observado {observed}"
    return (path / "stdout.log").read_text(), (path / "stderr.log").read_text()


def authenticated(path, cli, apk, signer, registered, *, expected=0, original=None):
    source = original or apk
    pinned(source)
    before = digest(apk)
    assert before == PINS[source]
    text, _ = attempt(path / "preflight", cli, "--preflight", apk, expected)
    assert f"SHA256={before}" in text and f"signer={signer}\n" in text
    assert f"registro de admissão: {'reconhecido' if registered else 'pendente'}" in text
    assert "sem concessão de execução" in text
    if expected == 0:
        assert "perfil visual estático: compatível" in text
    else:
        assert "perfil visual estático: incompatível" in text
    check, err = attempt(path / "check", cli, "--check", apk, 0 if registered else 3)
    assert ("perfil visual reconhecido" in check) if registered else ("sem linha revisada" in err)
    assert digest(apk) == before
    pinned(source)
    return text, check


def renamed(path, cli, baseline, source, signer, registered):
    path.mkdir()
    apk = path / "nome-arbitrario.bin"
    shutil.copyfile(source, apk)
    preflight, check = authenticated(path, cli, apk, signer, registered, original=source)
    assert preflight == (baseline / "preflight/stdout.log").read_text()
    assert check == (baseline / "check/stdout.log").read_text()


def unsigned(path, cli):
    pinned(UNSIGNED)
    text, err = attempt(path, cli, "--preflight", UNSIGNED, 3)
    assert "signer=" not in text and "assinatura" in err
    pinned(UNSIGNED)


def authenticated_content_altered(path, cli):
    pinned(COUNTER)
    path.mkdir()
    data = bytearray(COUNTER.read_bytes())
    # A deterministic ZIP metadata change in the original authenticated bytes.
    # The files and their ZIP CRCs remain intact.
    with ZipFile(COUNTER) as archive:
        first = archive.infolist()[0]
    data[first.header_offset + 10] ^= 1
    apk = path / "conteudo-autenticado-alterado.apk"
    apk.write_bytes(data)
    with ZipFile(apk) as archive:
        assert archive.testzip() is None
    text, err = attempt(path / "preflight", cli, "--preflight", apk, 3)
    assert "signer=" not in text and ("assinatura" in err or "APK inválido" in err)
    attempt(path / "check", cli, "--check", apk, 3)
    pinned(COUNTER)


def missing_sdk(path, cli):
    pinned(COUNTER)
    env = dict(os.environ, ANDROID_HOME=str(path / "sdk-ausente"))
    text, err = attempt(path / "preflight", cli, "--preflight", COUNTER, 4, env=env)
    assert "signer=" not in text and err.startswith("preflight:")
    check, _ = attempt(path / "check", cli, "--check", COUNTER, 0, env=env)
    assert "perfil visual reconhecido" in check
    pinned(COUNTER)


def disallowed_files(path, cli):
    path.mkdir()
    link = path / "link.apk"
    link.symlink_to(COUNTER)
    large = path / "large.apk"
    with large.open("wb") as stream:
        stream.truncate(16 * 1024 * 1024 + 1)
    for name, file in [("symlink", link), ("oversized", large), ("directory", path)]:
        text, _ = attempt(path / name / "preflight", cli, "--preflight", file, 3)
        assert "signer=" not in text
        attempt(path / name / "check", cli, "--check", file, 3)
    pinned(COUNTER)


def main():
    cli = Path(sys.argv[1]).resolve(strict=True)
    directory = suite_store.destination(suite_store.ROOT, "aet-169", uuid.uuid4().hex[:10])
    prefix = "aet062-"
    def case(name, contract, action, needs=(), expects=()):
        return Case(prefix + name, "AET-062", contract, action, tuple(prefix + n for n in needs), expects)

    plan = [
        [case("counter", "Fixture registrada", lambda path: authenticated(path, cli, COUNTER, FIXTURE_SIGNER, True))],
        [case("renamed", "Nome externo independente", lambda path: renamed(path, cli, directory / (prefix + "counter"), COUNTER, FIXTURE_SIGNER, True), ("counter",))],
        [case("calculator", "Linha externa revisada, target 36", lambda path: authenticated(path, cli, CALCULATOR, FOSSIFY_SIGNER, True))],
        [case("notes", "APK Notes autenticado, registro pendente", lambda path: authenticated(path, cli, NOTES, FOSSIFY_SIGNER, False))],
        [case("opencalc", "APK OpenCalc autenticado, registro pendente", lambda path: authenticated(path, cli, OPENCALC, OPEN_SIGNER, False))],
        [case("opencalc-renamed", "APK externo sob nome arbitrário", lambda path: renamed(path, cli, directory / (prefix + "opencalc"), OPENCALC, OPEN_SIGNER, False), ("opencalc",))],
        [case("platform", "Pacote da plataforma fora do perfil", lambda path: authenticated(path, cli, MUSIC, MUSIC_SIGNER, False, expected=3))],
        [case("unsigned", "Fixture unsigned", lambda path: unsigned(path, cli))],
        [case("authenticated-content-altered", "Cópia dos bytes autenticados alterada", lambda path: authenticated_content_altered(path, cli))],
        [case("missing-sdk", "Ferramenta indisponível", lambda path: missing_sdk(path, cli))],
        [case("file-types", "Arquivos recusados", lambda path: disallowed_files(path, cli), expects=("operação fora do perfil",))],
    ]
    if sys.argv[2:] == ["--only", "authenticated-content-altered"]:
        plan = [cohort for cohort in plan if cohort[0].name == prefix + "authenticated-content-altered"]
    elif sys.argv[2:]:
        raise SystemExit("preflight_cases.py <aether> [--only authenticated-content-altered]")
    return run(plan, directory, workers=1)


if __name__ == "__main__":
    sys.exit(main())
