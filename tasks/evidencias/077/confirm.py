"""CLI contract behind the installer. No launch, no persistent HOME."""
from pathlib import Path
import tempfile
import subprocess
import json
import os
import sys

cli, first, other = [Path(a).resolve() for a in sys.argv[1:]]
with tempfile.TemporaryDirectory(suffix=".noindex") as tmp:
    home = Path(tmp)
    env = dict(os.environ, ANDROID_HOME=os.environ.get("ANDROID_HOME", str(Path.home() / "Library/Android/sdk")), HOME=tmp)

    def call(*args):
        result = subprocess.run([cli, "install", *args], env=env, capture_output=True)
        print(*args[:1], result.returncode, result.stderr.decode())
        return result

    def inspect(apk):
        result = call("--preview", apk)
        result.check_returncode()
        line, icon = result.stdout.split(b"\n", 1)
        data = json.loads(line)
        assert data["label"] and data["scheme"] and data["size"] == apk.stat().st_size and icon
        return data

    invalid = home / "invalid.apk"
    invalid.write_bytes(b"not an APK")
    assert call("--preview", invalid).returncode != 0
    preview = inspect(first)
    assert inspect(other)["digest"] != preview["digest"]
    mismatch = call("--confirmed", preview["digest"], other)
    assert mismatch.returncode != 0 and b"APK mudou" in mismatch.stderr
    apps = home / "Applications"
    containers = home / "Library/Application Support/Aether/Applications"
    assert not apps.exists() and not containers.exists()
    call("--confirmed", preview["digest"], first).check_returncode()
    assert len(list(apps.glob("*.app"))) == 1
    folder, = containers.glob("*.aet")
    assert folder.stem == preview["package"]
    assert json.loads((folder / "manifest.json").read_text())["sha256"] == preview["digest"]
    print("Invalid, preview only, substitution denied, confirmed installation passed")
