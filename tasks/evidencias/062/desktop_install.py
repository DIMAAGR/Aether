"""Directed host-only install controls. Supply original APKs explicitly."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import plistlib
import subprocess
import tempfile


def digest(path):
    with path.open("rb") as src:
        return hashlib.file_digest(src, "sha256").hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=Path)
    parser.add_argument("apks", nargs="+", type=Path)
    args = parser.parse_args()
    sdk = os.environ.get("ANDROID_HOME", str(Path.home() / "Library/Android/sdk"))
    with tempfile.TemporaryDirectory(prefix="aet-install-") as temp:
        home = Path(temp).resolve()
        env = dict(os.environ, HOME=str(home), ANDROID_HOME=sdk)
        roots = home / "Library/Application Support/Aether/Applications"
        packages = set()
        for n, apk in enumerate(args.apks, 1):
            original = digest(apk)
            result = subprocess.run([args.cli, "install", apk], env=env, capture_output=True)
            if result.returncode:
                print(result.stdout.decode(), result.stderr.decode())
                raise RuntimeError(f"case {n} failed ({result.returncode})")
            folders = [p for p in roots.glob("*.aet") if p.stem not in packages]
            assert len(folders) == 1
            folder = folders[0]
            record = json.loads((folder / "manifest.json").read_bytes())
            assert folder.is_dir() and not folder.is_symlink()
            assert record["package"] == folder.stem and record["schema"] == "1.0"
            assert record["base"] == "package/base.apk"
            assert original == record["sha256"] == digest(folder / record["base"]) == digest(apk)
            assert not (folder / "volume").exists()
            packages.add(folder.stem)
            print(f"case {n}: directory and APK digest verified")
        launchers = list((home / "Applications").glob("*.app"))
        assert len(launchers) == len(packages)
        for launcher in launchers:
            info = plistlib.loads((launcher / "Contents/Info.plist").read_bytes())
            assert info["AetherCLI"] == str(args.cli.resolve())
            packages.remove(info["AetherPackage"])
            subprocess.run(["/usr/bin/codesign", "--verify", "--strict", launcher], check=True)
        assert not packages
        print(f"{len(launchers)} unique signed launchers")


if __name__ == "__main__":
    main()
