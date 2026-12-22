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
    parser.add_argument("--require-icons", action="store_true")
    args = parser.parse_args()
    sdk = os.environ.get("ANDROID_HOME", str(Path.home() / "Library/Android/sdk"))
    with tempfile.TemporaryDirectory(prefix="aet-install-") as temp:
        home = Path(temp).resolve()
        env = dict(os.environ, HOME=str(home), ANDROID_HOME=sdk)
        roots = home / "Library/Application Support/Aether/Applications"
        packages = set()
        for n, apk in enumerate(args.apks, 1):
            original = digest(apk)
            result = subprocess.run([args.cli, "install", "--yes", apk], env=env, capture_output=True)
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
            assert not list(folder.glob(".prepare-*"))
            runtime = folder / "runtime"
            if runtime.exists():
                assert b"volume de execu" in result.stdout
                assert (runtime / "volume").is_dir()
                assert (runtime / "launcher-v1").is_file()
                assert (runtime / "native-settings-v1").is_file()
                print(f"case {n}: sealed runtime prepared")
            elif b"pendente" not in result.stdout + result.stderr:
                assert b"existente conferido" in result.stdout
            packages.add(folder.stem)
            print(f"case {n}: directory and APK digest verified")
        launchers = list((home / "Applications").glob("*.app"))
        assert len(launchers) == len(packages)
        for launcher in launchers:
            info = plistlib.loads((launcher / "Contents/Info.plist").read_bytes())
            assert info["AetherCLI"] == str(args.cli.resolve())
            packages.remove(info["AetherPackage"])
            assert info["CFBundleDisplayName"] == info["CFBundleName"]
            folder = roots / (info["AetherPackage"] + ".aet")
            assert (folder / "launcher-name").read_text() == launcher.name
            if args.require_icons or "CFBundleIconFile" in info:
                assert info["CFBundleIconFile"] == "AppIcon.icns"
                icon = (launcher / "Contents/Resources/AppIcon.icns").read_bytes()
                assert icon[:4] == b"icns" and int.from_bytes(icon[4:8], "big") == len(icon)
                assert icon[8:12] == b"ic10" and icon[16:24] == b"\x89PNG\r\n\x1a\n"
                assert icon[32:40] == (1024).to_bytes(4, "big") * 2
                print("Retina icon verified")
            subprocess.run(["/usr/bin/codesign", "--verify", "--strict", launcher], check=True)
        assert not packages
        print(f"{len(launchers)} unique signed launchers")


if __name__ == "__main__":
    main()
