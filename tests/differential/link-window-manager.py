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


def audio_client(stage, inputs, arguments, *, parameters=False):
    """Build only the r1 JNI entry points used by the selected audio profile."""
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
    if parameters:
        arguments.append("-DAETHER_AUDIO_PARAMETERS")
        devices = verified("AudioDeviceTypeAddr.h",
                           "9dff67c44bed5d8412eb0fe947e11268ce41b6d100b11e23025a544009fb8bcd").decode()
        attrs = verified("android_media_AudioAttributes.h",
                         "a3dc21bb90e02775255525c86a04d8327aa79e6816ba9c14da3e362b6cfe4c79").decode()
        conversion = verified("android_media_AudioDeviceAttributes.h",
                              "f049bc895f6a6a39349b10ae87e68c706002b5a7b5a0cdaeb23fc14575aea9dd").decode()
        errors = verified("android_media_AudioErrors.h",
                          "1ed0ee27aed6e036586734d566128c6d1887601c2f48aedb60f6094422932fbe").decode()
        # AudioAttributes remain opaque and are allocated and converted by libandroid_runtime.
        declarations = (lines(devices, 32, 72) + lines(attrs, 27, 72) + lines(conversion, 29, 30)
                        + lines(errors, 27, 36) + declarations.removesuffix("};\n")
                        + lines(header, 161, 161) + lines(header, 398, 400)
                        + lines(header, 403, 405) + "};\n")
        callbacks += lines(jni, 266, 270) + lines(jni, 380, 399) + lines(jni, 498, 510)
        callbacks += lines(jni, 802, 838) + lines(jni, 2986, 3026)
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
    audio = parser.add_mutually_exclusive_group()
    audio.add_argument("--audio-policy", type=Path, help="same inputs with r1 setParameters")
    audio.add_argument("--audio-client", type=Path, help="r1 audio sources and verified client library")
    args = parser.parse_args()
    recipe = json.loads((HERE / "window-manager-link.json").read_text())
    lock = "audio-client-jni.lock" if args.audio_client else "window-manager-jni.lock"
    if args.audio_policy:
        lock = "audio-policy-jni.lock"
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
        if args.audio_client or args.audio_policy:
            arguments = recipe["arguments"]
            arguments[arguments.index("-o") + 1] = image
            audio_client(stage, args.audio_client or args.audio_policy, arguments,
                         parameters=bool(args.audio_policy))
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
