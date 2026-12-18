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
    audio.add_argument("--audio-policy", type=Path, help="verified audio profile with original AudioSystem registration")
    audio.add_argument("--audio-client", type=Path, help="r1 audio sources and verified client library")
    parser.add_argument("--visual", action="store_true")
    args = parser.parse_args()
    if args.visual and not args.audio_policy:
        parser.error("visual JNI requires the audio policy profile")
    recipe = json.loads((HERE / "window-manager-link.json").read_text())
    lock = "audio-client-jni.lock" if args.audio_client else "window-manager-jni.lock"
    if args.audio_policy:
        lock = "audio-policy-jni.lock"
    if args.visual:
        lock = "visual-jni.lock"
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
            if args.audio_policy:
                for name in ("libandroid_runtime.so", "audioflinger-aidl-cpp.so", "libaudioclient.so", "libhwui.so"):
                    path = "/system/lib64/" + name
                    records = (HERE / "window-manager-files.lock").read_text().splitlines()
                    with (args.audio_policy / name).open("rb") as library:
                        digest = hashlib.file_digest(library, "sha256").hexdigest()
                    if f"file {path} {digest}" not in records:
                        raise ValueError(f"unexpected audio dependency: {path}")
                # Use the same statsd APEX library as the hosted ART closure.
                stats = "/apex/com.android.os.statsd/lib64/libstatspull.so"
                digest, = [line.split()[0] for line in (HERE / "art.lock").read_text().splitlines()
                           if line.split()[1:] == [stats]]
                ARTIFACTS["Store"]().materialize(digest, stage / "libstatspull.so")
                arguments.append("libstatspull.so")
                # The original graphics registrar owns HardwareRenderer policy.
                arguments.remove("-DAETHER_HWUI_POLICY")
                arguments.remove("tests/fixtures/system-server/register_hwui_policy.cpp")
                arguments.remove("target/differential/framework-probe/upstream/MemoryPolicy.cpp")
                hwui = arguments.index("target/differential/aet-030-sensor-upstream/assets/libhwui.so")
                arguments[hwui] = str((args.audio_policy / "libhwui.so").resolve())
                process = (ROOT / "target/differential/framework-probe/upstream/android_util_Process.cpp").read_bytes()
                if hashlib.sha256(process).hexdigest() != "0b97cdd22d8c38cd3f707b122235a3c645d72254d76cb4867ef89b957e0ce9c5":
                    raise ValueError("unexpected android_util_Process.cpp")
                source = Path("tests/fixtures/system-server/register_audio_policy.cpp")
                # Only ProcessList's two capability queries. Registering the entire
                # Zygote would also expose fork, specialization and socket controls.
                def excerpt(digest, first, last):
                    path = ARTIFACTS["Store"]().object_path(digest)
                    data = path.read_bytes()
                    if hashlib.sha256(data).hexdigest() != digest:
                        raise ValueError("unexpected Zygote capability input")
                    return b"".join(data.splitlines(keepends=True)[first - 1:last])

                (stage / source.with_name("zygote-memory.inc")).write_bytes(
                    excerpt("2a39db03481d559d1ef8629ce713b142252ab61dc12fa3cb32bfeaec29549d29", 40, 47)
                    + excerpt("9ba3ef6aa4db5c6796fceb1f4ea97e282636c77c35e790edadb5928c165223ba", 2970, 2985))
                arguments.append("-DAETHER_COMPOSITOR_TOKEN")
                device = source.with_name("display_device.cpp")
                (stage / device).write_bytes((ROOT / device).read_bytes())
                # Use the runtime's WindowInfo conversion and libgui transaction.
                # Register the private display methods last to retain their scope.
                registrar = stage / next(arg for arg in arguments if arg.endswith(
                    "/register_window_manager_surface_session.cpp"))
                text = registrar.read_text()
                declaration = "int register_android_view_SurfaceSession(JNIEnv*);"
                private = "    if (!register_private_display(env)) return JNI_ERR;"
                if text.count(declaration) != 1 or text.count(private) != 1:
                    raise ValueError("unexpected SurfaceSession registrar")
                # TaskSnapshotController can request a snapshot on transition timeout.
                # Bind the original listener/finalizer. This does not grant capture:
                # the compositor still decides each request.
                text = text.replace(declaration,
                    "int register_android_window_ScreenCapture(JNIEnv*);\n"
                    "int register_android_view_SurfaceControl(JNIEnv*);\n" + declaration)
                # Installing an app with native code commits through the
                # original NativeLibraryHelper: copy or, with
                # extractNativeLibs=false, the stored and page-aligned checks.
                # Same r1 code as the read-only methods, from libandroid_runtime.
                text = text.replace(declaration,
                    "int register_com_android_internal_content_NativeLibraryHelper(JNIEnv*);\n" + declaration)
                text = text.replace(private,
                    "    if (android::register_com_android_internal_content_NativeLibraryHelper(env) != 0 || "
                    "env->ExceptionCheck()) return JNI_ERR;\n" + private)
                if args.visual:
                    text = text.replace(declaration, "int register_android_view_VelocityTracker(JNIEnv*);\n" + declaration)
                    text = text.replace(private,
                        "    if (android::register_android_view_VelocityTracker(env) != 0 || "
                        "env->ExceptionCheck()) return JNI_ERR;\n" + private)
                registrar.write_text(text.replace(private,
                    "    if (android::register_android_view_SurfaceControl(env) != 0 || "
                    "env->ExceptionCheck()) return JNI_ERR;\n"
                    "    if (android::register_android_window_ScreenCapture(env) != 0 || "
                    "env->ExceptionCheck()) return JNI_ERR;\n" + private))
                power = stage / next(arg for arg in arguments if arg.endswith("/power_init_input.cpp"))
                boost = (ROOT / source.with_name("power_boost.inc")).read_bytes()
                if hashlib.sha256(boost).hexdigest() != "cde9d788325b035d7f929d080e1e5588bc8adcf10d8cddcf32cb3ebd13f44153":
                    raise ValueError("unexpected power boost adapter")
                text = power.read_text()
                mode = '        {"nativeSetPowerMode",'
                if text.count(mode) != 1 or text.count("jboolean nativeSetPowerMode(") != 1:
                    raise ValueError("unexpected power registrar")
                text = text.replace("jboolean nativeSetPowerMode(", boost.decode() + "\njboolean nativeSetPowerMode(")
                power.write_text(text.replace(mode,
                    '        {"nativeSetPowerBoost", "(II)V", reinterpret_cast<void*>(nativeSetPowerBoost)},\n' + mode))
                (stage / source.with_name("process-memory.inc")).write_bytes(
                    b"".join(process.splitlines(keepends=True)[656:676]))
                (stage / source).write_bytes((ROOT / source).read_bytes())
                arguments[arguments.index(str(source.with_name("register_audio_capabilities.cpp")))] = str(source)
            else:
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
