"""Exercise managed, external APK admission without granting a legacy lab volume."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

cli = Path(sys.argv[1]).resolve()
apk = Path(sys.argv[2]).resolve()
sdk = os.environ.get("ANDROID_HOME", str(Path.home() / "Library/Android/sdk"))


def invoke(*args, expected):
    result = subprocess.run([cli, *args], env=env, capture_output=True)
    sys.stdout.buffer.write(result.stdout)
    sys.stderr.buffer.write(result.stderr)
    assert result.returncode == expected
    assert b"surfaceflinger:" not in result.stderr
    assert b"launcher dev." not in result.stdout
    return result.stdout if expected == 0 else result.stderr


with tempfile.TemporaryDirectory(prefix="aether-pending-") as tmp:
    home = Path(tmp).resolve()
    env = dict(os.environ, HOME=str(home), ANDROID_HOME=str(home / "missing-sdk"))
    assert b"apksigner.jar" in invoke("install", apk, expected=3)
    assert not (home / "Applications").exists()
    env["ANDROID_HOME"] = sdk
    def inventory():
        rows = invoke("list", "apps", "--json", expected=0).splitlines()
        return [json.loads(line) for line in rows]

    before = inventory()
    invoke("install", apk, expected=0)
    root = home / "Library/Application Support/Aether/Applications"
    directory, = root.glob("*.aet")
    runtime = directory / "runtime"
    receipt = runtime / "launcher-v1"
    assert receipt.is_file() and not (runtime / "pending-install-v1").exists()
    original = receipt.read_bytes()
    invoke("install", apk, expected=0)
    assert original == receipt.read_bytes()
    # An unrelated incomplete installation must not affect a targeted lookup.
    broken = root / "org.example.other.aet"
    broken.mkdir()

    # Pending Android volumes are workspace-scoped even under a temporary HOME.
    # Preserve the separate state if Notes already has one.
    def check_list(expected):
        rows = inventory()

        def states(name):
            return [r["state"] for r in rows if r["package"] == name]

        assert states("org.example.other") == ["incomplete"]
        previous = [r for r in before if r["package"] == directory.stem]
        if previous:
            assert [r for r in rows if r["package"] == directory.stem] == previous
        else:
            assert states(directory.stem) == [expected]
        assert b"org.example.other  instala" in invoke("list", "apps", expected=0)

    check_list("container-only")
    (broken / "manifest.json").write_bytes(b"{}")
    (broken / "manifest.json").chmod(0o600)
    for target in (directory, directory.stem):
        assert directory.stem.encode() in invoke("resolve", target, expected=0)
        for mode in ("hybrid", "systemserver"):
            assert b"--regime quickcore" in invoke("run", target, "--regime", mode, "--hold", "1", expected=3)
    assert original == (runtime / "launcher-v1").read_bytes()
    source = directory / "package/base.apk"
    data = source.read_bytes()
    source.write_bytes(data[:-1] + bytes([data[-1] ^ 1]))
    assert b"APK alterado" in invoke("run", directory.stem, "--regime", "quickcore", expected=3)
    source.write_bytes(data)
    receipt = directory / "manifest.json"
    receipt.write_bytes(b"{}")
    check_list("incomplete")
    for target in (directory, directory.stem):
        for command in ("run", "resolve"):
            error = invoke(command, target, expected=3)
            assert "manifesto .aet inválido".encode() in error
            assert b"AET-062" not in error
    assert original == (runtime / "launcher-v1").read_bytes()
    print("External desktop preparation, resolution, regime separation and integrity verified")
