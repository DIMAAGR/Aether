#!/usr/bin/env python3
"""Relink the pinned WindowManager JNI from the diagnostic input bundle."""
import argparse
import hashlib
import json
from pathlib import Path, PurePosixPath
import runpy
import subprocess
import tarfile
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
ARTIFACTS = runpy.run_path(str(ROOT / "tests/support/artifacts.py"))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    recipe = json.loads((HERE / "window-manager-link.json").read_text())
    expected, image = (HERE / "window-manager-jni.lock").read_text().split()
    output = args.output.absolute()
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=".window-manager-link-", dir=output.parent) as work:
        stage = Path(work)
        archive = stage / "inputs.tar.gz"
        ARTIFACTS["Store"]().materialize(recipe["input_sha256"], archive)
        with tarfile.open(archive, "r:gz") as bundle:
            for member in bundle:
                path = PurePosixPath(member.name)
                if not member.isfile() or path.is_absolute() or ".." in path.parts:
                    raise ValueError(f"entrada de compilação inválida: {member.name}")
                bundle.extract(member, stage, filter="data")
        clang = subprocess.check_output(
            ["/bin/sh", "-ec", '. tests/fixtures/ndk.sh; printf "%s" "$ndk_bin/clang++"'],
            cwd=ROOT, text=True,
        )
        subprocess.run([clang, *recipe["arguments"]], cwd=stage, check=True)
        with (stage / image).open("rb") as result:
            observed = hashlib.file_digest(result, "sha256").hexdigest()
        if observed != expected:
            raise ValueError(f"JNI {image}: SHA-256 {observed}, esperado {expected}")
        ARTIFACTS["clone"](stage / image, output)
    print(f"{observed}  {output}")


if __name__ == "__main__":
    main()
