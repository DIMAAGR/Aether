"""G10.3ag: app-UID HandlerThread on the dedicated Android reference."""
from pathlib import Path
import os
import re
import runpy
import secrets
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tests/support"))
import batch
import suite_store

visual = runpy.run_path(str(ROOT / "tests/differential/visual-probes.py"))
SDK = visual["SDK"]
TOOLS = SDK / "build-tools/36.1.0"
SOURCE = ROOT / "tests/fixtures/quickcore/priority"
PACKAGE = "dev.aether.probes.priority"


def build(run, tmp):
    platform = SDK / "platforms/android-35/android.jar"
    classes, dex = tmp / "classes", tmp / "dex"
    classes.mkdir()
    dex.mkdir()
    base = tmp / "base.apk"
    run("resources", TOOLS / "aapt2", "link", "-I", platform, "--manifest",
        SOURCE / "AndroidManifest.xml", "--min-sdk-version", "35", "--target-sdk-version", "35",
        "--version-code", "1", "--version-name", "1", "-o", base)
    run("javac", "javac", "--release", "11", "-cp", platform, "-d", classes, SOURCE / "PriorityProbe.java")
    run("dex", TOOLS / "d8", "--release", "--min-api", "35", "--lib", platform,
        "--output", dex, *sorted(classes.rglob("*.class")))
    os.utime(dex / "classes.dex", (315619200, 315619200))
    run("archive", "zip", "-X", "-j", base, dex / "classes.dex", env=dict(os.environ, TZ="UTC"))
    lib = tmp / "lib/arm64-v8a/libpriority_child.so"
    lib.parent.mkdir(parents=True)
    run("native", "sh", "-ec", """
. tests/fixtures/ndk.sh
"$ndk_bin/clang" --target=aarch64-linux-android35 -O2 -Wall -Wextra -Werror -fPIC -shared \
    -Wl,-z,now,-z,max-page-size=16384,-soname,libpriority_child.so "$1" -o "$2"
""", "priority", SOURCE / "child.c", lib)
    os.utime(lib, (315619200, 315619200))
    run("library", "sh", "-ec", 'cd "$1"; exec zip -0 -X base.apk lib/arm64-v8a/libpriority_child.so',
        "priority", tmp, env=dict(os.environ, TZ="UTC"))
    aligned = tmp / "aligned.apk"
    run("align", TOOLS / "zipalign", "-P", "16", "4", base, aligned)
    run("identity", "shasum", "-a", "256", aligned)
    key, apk = tmp / "probe.p12", tmp / "probe.apk"
    env = dict(os.environ, PROBE_PASS=secrets.token_hex(16))
    run("key", "keytool", "-genkeypair", "-keystore", key, "-storetype", "PKCS12",
        "-storepass:env", "PROBE_PASS", "-keyalg", "EC", "-alias", "probe", "-dname", "CN=Aether", env=env)
    run("sign", TOOLS / "apksigner", "sign", "--ks", key, "--ks-pass", "env:PROBE_PASS",
        "--out", apk, aligned, env=env)
    run("verify", TOOLS / "apksigner", "verify", apk)
    return apk


def validate(output):
    if output.splitlines().count("INSTRUMENTATION_CODE: -1") != 1:
        raise ValueError("incomplete instrumentation")
    states, native = {}, {}
    for line in output.splitlines():
        if not line.startswith("INSTRUMENTATION_RESULT: "):
            continue
        key, data = line.removeprefix("INSTRUMENTATION_RESULT: ").split("=", 1)
        if key in states or key in native:
            raise ValueError("duplicate observation")
        if key.startswith("native"):
            native[key] = tuple(map(int, data.split(",")))
            continue
        uid, tid, nice, java, groups = data.split(",", 4)
        states[key] = int(uid), int(tid), int(nice), int(java), groups
    if set(states) != {"creator", "before", "foreground", "child", "restored", "after",
                       "managed", "managedChild", "managedRestored"}:
        raise ValueError("incomplete thread inventory")
    uid, worker, _, _, _ = states["before"]
    expected = {"nativeForeground": -2, "nativeManaged": -2, "nativeRestored": 0}
    if native.keys() != expected.keys():
        raise ValueError("incomplete native samples")
    for key, (child_uid, tid, nice, policy) in native.items():
        if (child_uid != uid or tid <= 0 or tid in (worker, states["creator"][1])
                or nice != expected[key] or policy != 0):
            raise ValueError("unexpected native child priority or identity")
    tids = {states[key][1] for key in ("creator", "before", "child")}
    if (not 10000 <= uid < 20000 or len(tids) != 3 or min(tids) <= 0
            or any(value[0] != uid or not value[4] or not 1 <= value[3] <= 10 for value in states.values())
            or states["before"][2:4] != (0, 5) or states["foreground"][1:4] != (worker, -2, 5)
            or states["managed"][1:4] != (worker, -2, 6)
            or states["managedChild"][1] <= 0 or states["managedChild"][1] in {worker, states["creator"][1]}
            or states["child"][2:4] != (0, 5) or states["managedChild"][2:4] != (-2, 6)
            or states["managedRestored"] != states["before"]
            or states["before"] != states["restored"] or states["creator"] != states["after"]):
        raise ValueError("unexpected priority or thread identity")


def collect(path):
    path.mkdir(mode=0o700)
    def run(label, *command, env=None):
        with (path / (label + ".stdout")).open("xb") as out, (path / (label + ".stderr")).open("xb") as err:
            result = subprocess.run(command, cwd=ROOT, env=env, stdout=out, stderr=err, timeout=90)
        (path / (label + ".exit")).write_text(f"{result.returncode}\n")
        result.check_returncode()
        return (path / (label + ".stdout")).read_text()

    with tempfile.TemporaryDirectory() as temp:
        apk = build(run, Path(temp))
        ref = ROOT / "tests/differential/reference.sh"
        run("reference", ref, "check")
        serial = run("serial", ref, "serial").strip()
        if not re.fullmatch(r"emulator-\d+", serial):
            raise ValueError("missing dedicated AVD")
        adb = SDK / "platform-tools/adb", "-s", serial
        if run("absent", *adb, "shell", "pm", "list", "packages", "-u", PACKAGE).strip():
            raise batch.Blocked("existing probe")
        if "Success" not in run("install", *adb, "install", "--no-streaming", apk).splitlines():
            raise RuntimeError("installation not confirmed")
        try:
            validate(run("probe", *adb, "shell", "am", "instrument", "-w", PACKAGE + "/.PriorityProbe"))
        finally:
            if "Success" not in run("remove", *adb, "uninstall", PACKAGE).splitlines():
                raise RuntimeError("removal not confirmed")


if __name__ == "__main__":
    folder = suite_store.destination(suite_store.ROOT, "aet-169", secrets.token_hex(5))
    case = batch.Case("priority", "AET-169", "HandlerThread foreground no Android", collect)
    status = batch.run([[case]], folder, workers=1)
    sys.exit(status)
