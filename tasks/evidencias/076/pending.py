"""Separate an SDK prerequisite, an installed desktop package and launch admission."""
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
    return result.stderr


with tempfile.TemporaryDirectory(prefix="aether-pending-") as tmp:
    home = Path(tmp).resolve()
    env = dict(os.environ, HOME=str(home), ANDROID_HOME=str(home / "missing-sdk"))
    assert b"apksigner.jar" in invoke("install", apk, expected=3)
    assert not (home / "Applications").exists()
    env["ANDROID_HOME"] = sdk
    invoke("install", apk, expected=0)
    root = home / "Library/Application Support/Aether/Applications"
    directory, = root.glob("*.aet")
    assert not (directory / "runtime").exists()
    # An unrelated incomplete installation must not affect a targeted lookup.
    (root / "org.example.other.aet").mkdir()
    for target in (directory, directory.stem):
        assert b"AET-062" in invoke("resolve", target, expected=3)
        for mode in ("quickcore", "hybrid", "systemserver"):
            assert b"AET-062" in invoke("run", target, "--regime", mode, "--hold", "1", expected=3)
    assert not (directory / "runtime").exists()
    print("Pending desktop installation, resolve and all three regimes verified")
