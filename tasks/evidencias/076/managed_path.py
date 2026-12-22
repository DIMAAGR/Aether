"""Directed AET-076 controls. Only change the temporary desktop container."""
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

cli = Path(sys.argv[1]).resolve()
apk = Path(sys.argv[2]).resolve()
package = "dev.aether.probes.counter"


def check(*args, denied=False):
    result = subprocess.run([cli, *args], env=env, capture_output=True)
    sys.stdout.buffer.write(result.stdout)
    sys.stderr.buffer.write(result.stderr)
    assert (result.returncode != 0) == denied, (args, result.returncode)
    if denied:
        assert b"surfaceflinger:" not in result.stderr
        assert b"launcher dev." not in result.stdout
    return result.stdout


with tempfile.TemporaryDirectory(prefix="aether-path-") as tmp:
    home = Path(tmp).resolve()
    env = dict(os.environ, HOME=str(home))
    check("install", "--yes", apk)
    directory = home / "Library/Application Support/Aether/Applications" / (package + ".aet")
    assert directory.is_dir()
    by_name = check("resolve", package)
    assert b"CounterActivity" in by_name
    assert check("resolve", directory) == by_name
    assert check("resolve", str(directory) + "/") == by_name
    copy = home / directory.name
    copy.mkdir()
    shutil.copytree(directory / "package", copy / "package")
    shutil.copy(directory / "manifest.json", copy)
    check("resolve", copy, denied=True)
    shutil.rmtree(copy)
    copy.symlink_to(directory)
    check("resolve", copy, denied=True)
    check("resolve", str(copy) + "/", denied=True)
    for path in [directory / "manifest.json", directory / "package/base.apk"]:
        original = path.read_bytes()
        path.write_bytes(bytes([original[0] ^ 1]) + original[1:])
        check("resolve", directory, denied=True)
        check("resolve", package, denied=True)
        check("run", directory, "--regime", "quickcore", "--hold", "1", denied=True)
        path.write_bytes(original)
        assert check("resolve", package) == by_name
    print("Managed path, trailing slash, copied directory, link, receipt and APK controls passed")
