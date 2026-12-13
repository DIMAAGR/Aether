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


def audio_client(stage, inputs, arguments):
    """Use r1 source slices only for the two registrations made by AudioSystemAdapter."""
    def verified(file, expected):
        data = (inputs / file).read_bytes()
        if hashlib.sha256(data).hexdigest() != expected:
            raise ValueError(f"unexpected audio input: {file}")
        return data

    jni = verified("android_media_AudioSystem.cpp",
                   "2b3eb19d95bd8607a49024f841cbc29a02a0e2bd204dffe61967183466c58592").decode()
    header = verified("AudioSystem.h",
                      "3775a8718551a9f4a8342a3a01b05cee9d26b31226e16964c250a0c69e4c3d57").decode()
    library = verified("libaudioclient.so",
                       "385e3009956f58bfa69ab101a3c9df2a7c96065b9ae8d46a023ea363397be095")
    (stage / "libaudioclient.so").write_bytes(library)
    # Retain just the static ABI, with no AudioSystem object or platform header tree.
    def lines(source, first, last):
        return "".join(source.splitlines(keepends=True)[first - 1:last])

    declarations = (lines(header, 87, 88) + "class AudioSystem { public:\n"
                    + lines(header, 176, 177) + "};\n")
    callbacks = lines(jni, 621, 648) + lines(jni, 2056, 2065)
    folder = Path("tests/fixtures/system-server")
    (stage / folder / "audio-client.inc").write_text(
        declarations + callbacks.replace("AndroidRuntime::getJNIEnv()", "binderFrameworkEnv()"))
    source = folder / "register_audio_client.cpp"
    (stage / source).write_bytes((ROOT / source).read_bytes())
    arguments[arguments.index(str(folder / "register_audio_capabilities.cpp"))] = str(source)
    arguments.append("libaudioclient.so")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--audio-client", type=Path, help="r1 audio sources and verified client library")
    args = parser.parse_args()
    recipe = json.loads((HERE / "window-manager-link.json").read_text())
    lock = "audio-client-jni.lock" if args.audio_client else "window-manager-jni.lock"
    expected, image = (HERE / lock).read_text().split()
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
        if args.audio_client:
            arguments = recipe["arguments"]
            arguments[arguments.index("-o") + 1] = image
            audio_client(stage, args.audio_client, arguments)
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
