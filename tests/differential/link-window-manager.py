#!/usr/bin/env python3
"""Relink the pinned WindowManager JNI from the diagnostic input bundle."""
import argparse
import hashlib
import json
import re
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


# AET-156 I2b. Units of the recipe that copy libandroid_runtime (frameworks/base
# core/jni) or libinputflinger_base. With --canonical-runtime the SystemServer
# Binder integration runs the original AndroidRuntime::startReg, as Zygote does
# before SystemServer.main, so these copies and their registrations go away and
# libandroid_servers keeps services/core/jni and Aether's own registrars.
RUNTIME_COPIES = (
    "target/differential/framework-probe/upstream/hwbinder-jni/hwbinder/EphemeralStorage.cpp",
    *(f"target/differential/aet-030/native-server/hwbinder-jni/{unit}.cpp"
      for unit in ("HwBinder", "HwBlob", "HwParcel", "HwRemoteBinder", "NativeHandle", "HidlMemory")),
    *(f"target/differential/aet-030/native-server/sqlite-jni/{unit}.cpp"
      for unit in ("CursorWindow", "SQLiteCommon", "SQLiteConnection", "SQLiteDebug", "SQLiteGlobal",
                   "SQLiteRawStatement")),
    *(f"target/differential/aet-030/native-server/{unit}.cpp"
      for unit in ("class-loader-factory", "memory-int-array", "selinux", "file-observer", "resource-timer")),
    "target/differential/framework-probe/upstream/android_net_LocalSocketImpl.cpp",
    "tests/fixtures/system-server/register_meminfo.cpp",
    "tests/fixtures/system-server/register_process_stats.cpp",
    # It defined AndroidRuntime::getJNIEnv over the copied Binder environment.
    "target/differential/aet-030-sensor-upstream/jni_env.cpp",
    *(f"target/differential/aet-030-input-upstream/{unit}.o"
      for unit in ("android_hardware_display_DisplayViewport", "android_hardware_input_InputApplicationHandle",
                   "android_view_InputChannel", "android_view_InputDevice", "android_view_KeyCharacterMap",
                   "android_view_KeyEvent", "android_view_MotionEvent", "android_view_PointerIcon",
                   "android_view_VerifiedKeyEvent", "android_view_VerifiedMotionEvent",
                   "InputReaderBase", "VibrationElement")),
    *(f"target/differential/aet-030-sensor-upstream/{unit}.o"
      for unit in ("android_hardware_SensorManager", "android_hardware_HardwareBuffer",
                   "android_graphics_GraphicBuffer", "core_jni_helpers", "android_view_TunnelModeEnabledListener",
                   "jni_common", "input_window_handle_region", "android_window_WindowInfosListener",
                   "android_os_PerformanceHintManager", "android_view_SurfaceSession")),
    # Unmodified r1 android_view_InputEventReceiver.cpp (da234b52…).
    "target/m05-window-manager/input-receiver/receiver.o",
)
COPIED_INTEGRATIONS = (
    "target/differential/framework-probe/libaether_framework_binder.so",
    "target/differential/framework-probe/libaether_framework_queue.so",
    "target/differential/framework-probe/libaether_system_server_binder_pool.so",
)
# Registrations startReg already performs with the original implementation:
# every name is in gRegJNI of the r1 AndroidRuntime.cpp (8afdfcaf…).
# DisplayViewport is not, so the registrar keeps calling it, now bound to
# the original in libandroid_runtime.
STARTREG_REGISTRATIONS = (
    "register_android_os_HwBinder", "register_android_os_HwBlob", "register_android_os_HwParcel",
    "register_android_os_HwRemoteBinder", "register_android_os_NativeHandle", "register_android_os_HidlMemory",
    "register_android_database_CursorWindow", "register_android_database_SQLiteConnection",
    "register_android_database_SQLiteGlobal", "register_android_database_SQLiteDebug",
    "register_android_database_SQLiteRawStatement", "register_com_android_internal_os_ClassLoaderFactory",
    "register_android_util_MemoryIntArray", "register_android_os_SELinux", "register_android_net_LocalSocketImpl",
    "register_android_content_res_ResourceTimer", "register_android_view_InputApplicationHandle", "register_android_view_InputChannel",
    "register_android_view_InputEventReceiver", "register_android_view_InputDevice",
    "register_android_view_KeyCharacterMap", "register_android_view_KeyEvent", "register_android_view_MotionEvent",
    "register_android_view_PointerIcon", "register_android_view_VerifiedKeyEvent",
    "register_android_view_VerifiedMotionEvent", "register_android_graphics_GraphicBuffer",
    "register_android_hardware_HardwareBuffer", "register_android_hardware_SensorManager",
    "register_android_view_TunnelModeEnabledListener", "register_jni_common",
    "register_android_view_InputWindowHandle", "register_android_window_WindowInfosListener",
    "register_android_os_PerformanceHintManager", "register_android_view_SurfaceSession",
)


# AET-157. BatteryStatsService's handler thread collects CPU power stats
# through the original r1 CpuPowerStatsCollector over libtimeinstate. Without
# it the thread dies at boot, and the shutdown waits on it forever.
CPU_POWER_STATS = (
    ("6fc43749a34a4ec14d22dfd553abc30c9b1c0e343c6d2afbf302d789433ca2de", "frameworks/base",
     "services/core/jni/com_android_server_power_stats_CpuPowerStatsCollector.cpp"),
    ("cbdde5e936d9a923392a82df8ac25f49b8b68b349d31a235b2fffc4cd5243e20", "frameworks/native",
     "libs/cputimeinstate/cputimeinstate.h"),
)


def upstream_source(digest, repo, path):
    """The r1 file from the store, fetched once and verified before use."""
    store = ARTIFACTS["Store"]()
    target = store.object_path(digest)
    if not target.exists():
        with tempfile.TemporaryDirectory() as work:
            encoded = Path(work) / "source.b64"
            subprocess.run(["curl", "-fsSL", "--max-time", "30", "-o", encoded,
                            f"https://android.googlesource.com/platform/{repo}/+/android-15.0.0_r1/{path}?format=TEXT"],
                           check=True)
            decoded = Path(work) / "source"
            subprocess.run(["base64", "-D", "-i", encoded, "-o", decoded], check=True)
            store.put(decoded, digest)
    data = target.read_bytes()
    if hashlib.sha256(data).hexdigest() != digest:
        raise ValueError(f"unexpected r1 source: {path}")
    return data


def capture_state(stage, system, arguments):
    """Reuse the pinned r1 listener with the hosted VM and original audio client."""
    header = upstream_source("3775a8718551a9f4a8342a3a01b05cee9d26b31226e16964c250a0c69e4c3d57",
                             "frameworks/av", "media/libaudioclient/include/media/AudioSystem.h")
    jni = upstream_source("07423be82b167175ec5caa1ed7feba9ec65d541d5db286a8708744c3d82eeef0",
                          "frameworks/base", "services/core/jni/"
                          "com_android_server_soundtrigger_middleware_ExternalCaptureStateTracker.cpp")
    source = Path("tests/fixtures/system-server/capture_state.cpp")
    (stage / source).write_bytes((ROOT / source).read_bytes())
    abi = b"".join(header.splitlines(keepends=True)[697:719])
    (stage / source.with_name("capture-abi.inc")).write_bytes(abi)
    listener = jni[jni.index(b"class Listener :"):jni.index(b"}  // namespace")]
    # Never hand the client a listener with a failed JNI global reference.
    listener = listener.replace(b"    status_t status =", b"    if (env->ExceptionCheck()) return;\n    status_t status =")
    (stage / source.with_name("capture-listener.inc")).write_bytes(
        listener.replace(b"AndroidRuntime::getJNIEnv()", b"runtimeEnv()"))
    arguments.extend([str(source), str((system / "libaudioclient.so").resolve())])


def cpu_power_stats(stage, system, arguments, registrar):
    source, header = (upstream_source(*entry) for entry in CPU_POWER_STATS)
    folder = Path("cpu-power-stats")
    (stage / folder).mkdir()
    (stage / folder / "cputimeinstate.h").write_bytes(header)
    # core_jni_helpers.h is libandroid_runtime's; the unit uses only JNIHelp and status_t.
    include = b'#include "core_jni_helpers.h"\n'
    if source.count(include) != 1:
        raise ValueError("unexpected CpuPowerStatsCollector includes")
    (stage / folder / "CpuPowerStatsCollector.cpp").write_bytes(
        source.replace(include, b"#include <nativehelper/JNIHelp.h>\n#include <utils/Errors.h>\n"))
    library = (system / "libtimeinstate.so").read_bytes()
    if hashlib.sha256(library).hexdigest() != "de30dd0589cec495dde837d2f71d6647f7260a86457def817223edd9691a3c1a":
        raise ValueError("unexpected libtimeinstate.so")
    (stage / "libtimeinstate.so").write_bytes(library)
    arguments.extend([f"-I{folder}", str(folder / "CpuPowerStatsCollector.cpp"), "libtimeinstate.so"])
    text = registrar.read_text()
    private = "    if (!register_private_display(env)) return JNI_ERR;"
    declaration = "int register_android_view_SurfaceSession(JNIEnv*);"
    if text.count(private) != 1 or text.count(declaration) != 1:
        raise ValueError("unexpected SurfaceSession registrar")
    text = text.replace(declaration,
        "int register_android_server_power_stats_CpuPowerStatsCollector(JNIEnv*);\n" + declaration)
    registrar.write_text(text.replace(private,
        "    if (android::register_android_server_power_stats_CpuPowerStatsCollector(env) != 0 || "
        "env->ExceptionCheck()) return JNI_ERR;\n" + private))


def canonical_runtime(stage, system, arguments, registrar, original):
    """Drop the runtime copies; keep hosted overrides, registered after startReg.

    original: the registrations of libandroid_runtime the audio profile added,
    which startReg now performs too.
    """
    for unit in RUNTIME_COPIES:
        if arguments.count(unit) != 1:
            raise ValueError(f"unexpected recipe unit: {unit}")
        arguments.remove(unit)
    for library in COPIED_INTEGRATIONS:
        if library not in arguments:
            raise ValueError(f"unexpected recipe library: {library}")
        while library in arguments:
            arguments.remove(library)
    # VibrationElement and InputReaderBase come from the profile's original.
    base = (system / "libinputflinger_base.so").read_bytes()
    if hashlib.sha256(base).hexdigest() != "394b989f7295d0b20c53b3602b3d5bb8c7734bb85bc560f94e4b6058106ebc1f":
        raise ValueError("unexpected libinputflinger_base.so")
    (stage / "libinputflinger_base.so").write_bytes(base)
    arguments.append("libinputflinger_base.so")
    # Hosted units that asked the copied Binder for the thread's JNIEnv bind to
    # the original AndroidRuntime::getJNIEnv, the same GetEnv on the same VM.
    power = stage / "target/differential/aet-030-input-upstream/power_init_input.cpp"
    declaration = "namespace android { JNIEnv* binderFrameworkEnv(); }"
    text = power.read_text()
    if text.count(declaration) != 1:
        raise ValueError("unexpected power registrar environment")
    power.write_text(text.replace(declaration, "namespace android { JNIEnv* binderFrameworkEnv() "
                                  'asm("_ZN7android14AndroidRuntime9getJNIEnvEv"); }'))
    hosted = "target/differential/aet-030-input-upstream/input-hosted.o"
    objcopy = subprocess.check_output(
        ["/bin/sh", "-ec", '. tests/fixtures/ndk.sh; printf "%s" "$ndk_bin/llvm-objcopy"'], cwd=ROOT, text=True)
    subprocess.run([objcopy, "--redefine-sym",
                    "_ZN7android18binderFrameworkEnvEv=_ZN7android14AndroidRuntime9getJNIEnvEv",
                    stage / hosted], check=True)
    # Both Debug memory excerpts are byte-identical to r1. startReg registers
    # their originals and initializes the one Debug.MemoryInfo field table.
    # Keep the actual BatteryStats/LowMemDetector/OomConnection registrars.
    arguments.remove("-DAETHER_MEMINFO")
    text = registrar.read_text()
    meminfo = "#ifdef AETHER_MEMINFO\n    if (!register_meminfo(env)) {\n        return JNI_ERR;\n    }\n#endif\n"
    debug_observer = ("    if (android::register_android_os_Debug(env) != 0 || env->ExceptionCheck() ||\n"
                      "        android::register_android_os_FileObserver(env) != 0 || env->ExceptionCheck() ||\n        ")
    if text.count(meminfo) != 1 or text.count(debug_observer) != 1:
        raise ValueError("unexpected Debug and FileObserver registration sites")
    text = text.replace(meminfo, "", 1).replace(debug_observer, "    if (", 1)
    for name in (*STARTREG_REGISTRATIONS, *original):
        pattern = re.compile(rf"^ *if \((?:android::)?{name}\(env\) != 0 \|\| env->ExceptionCheck\(\)\) "
                             r"return JNI_ERR;\n", re.M)
        text, count = pattern.subn("", text)
        if count != 1:
            raise ValueError(f"unexpected registration of {name}: {count}")
    if "register_android_os_FileObserver(env)" in text:
        raise ValueError("unexpected FileObserver registration")
    registrar.write_text(text)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    audio = parser.add_mutually_exclusive_group()
    audio.add_argument("--audio-policy", type=Path, help="verified audio profile with original AudioSystem registration")
    audio.add_argument("--audio-client", type=Path, help="r1 audio sources and verified client library")
    parser.add_argument("--visual", action="store_true")
    parser.add_argument("--canonical-runtime", action="store_true",
                        help="AET-156 I2b: no libandroid_runtime copies; startReg registers them")
    args = parser.parse_args()
    if args.visual and not args.audio_policy:
        parser.error("visual JNI requires the audio policy profile")
    recipe = json.loads((HERE / "window-manager-link.json").read_text())
    lock = "audio-client-jni.lock" if args.audio_client else "window-manager-jni.lock"
    if args.audio_policy:
        lock = "audio-policy-jni.lock"
    if args.visual:
        lock = "visual-jni.lock"
    if args.canonical_runtime:
        if not args.audio_policy:
            parser.error("the canonical runtime requires the audio policy profile")
        if args.visual:
            # startReg registers VelocityTracker: both SystemServers share one JNI.
            parser.error("the canonical runtime has a single SystemServer JNI; drop --visual")
        lock = lock.replace("-jni.lock", "-canonical-jni.lock")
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
                if args.canonical_runtime:
                    arguments.extend(["-DAETHER_SDR_OUTPUT", "-DAETHER_NO_SUSPEND_EVENTS",
                                      "-DAETHER_CANONICAL_RUNTIME"])
                    rails = source.with_name("register_battery_rails.cpp")
                    (stage / rails).write_bytes((ROOT / rails).read_bytes())
                    # The hosted product has no Android thermal HAL. Keep the
                    # framework's own AppOps and permission enforcement.
                    hardware = source.with_name("hardware_properties.cpp")
                    (stage / hardware).write_bytes((ROOT / hardware).read_bytes())
                    arguments.append(str(hardware))
                    capture_state(stage, args.audio_policy, arguments)
                    text = registrar.read_text()
                    if text.count(private) != 1 or text.count(declaration) != 1:
                        raise ValueError("missing private registration site")
                    text = text.replace(declaration,
                        "int register_hosted_capture_state(JNIEnv*);\n"
                        "int register_hosted_hardware_properties(JNIEnv*);\n" + declaration)
                    registrar.write_text(text.replace(private,
                        "    if (android::register_hosted_capture_state(env) != 0 || env->ExceptionCheck()) return JNI_ERR;\n"
                        "    if (android::register_hosted_hardware_properties(env) != 0 || env->ExceptionCheck()) return JNI_ERR;\n" + private))
                    canonical_runtime(stage, args.audio_policy, arguments, registrar, (
                        "register_android_view_SurfaceControl", "register_android_window_ScreenCapture",
                        "register_android_graphics_classes", "register_com_android_internal_content_NativeLibraryHelper",
                        *(("register_android_view_VelocityTracker",) if args.visual else ())))
                    cpu_power_stats(stage, args.audio_policy, arguments, registrar)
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
