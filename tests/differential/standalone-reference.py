"""Compare standalone SystemServer namespace creation and JNI loading."""
import os
from pathlib import Path
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
SDK = Path(os.environ.get("ANDROID_HOME", Path.home() / "Library/Android/sdk"))
JAR = "/apex/com.android.tethering/javalib/service-connectivity.jar"
LIB = "libservice-connectivity.so"
subprocess.run([HERE / "reference.sh", "check"], check=True)
serial = subprocess.check_output([HERE / "reference.sh", "serial"], text=True).strip()


def shell(*args):
    return subprocess.check_output([SDK / "platform-tools/adb", "-s", serial, "shell", *args],
                                   text=True, timeout=20).strip()


def contract(lines):
    config = re.search(r"Configuring (clns-shared-\d+) for other apk " + re.escape(JAR)
                       + r"\. (target_sdk_version=.+)", lines)
    if not config:
        raise RuntimeError("no standalone namespace record, check boot log retention")
    load = f"Load {LIB} using ns {config[1]} from class loader (caller={JAR}): ok"
    if load not in lines[config.end():]:
        raise RuntimeError(load)
    print(config[0], load, sep="\n")
    return config[2]


if (JAR not in shell("printenv", "STANDALONE_SYSTEMSERVER_JARS").split(":")
        or JAR in shell("printenv", "SYSTEMSERVERCLASSPATH").split(":")):
    raise RuntimeError("standalone role differs")
pid = int(shell("pidof", "system_server"))
reference = shell(f"logcat --pid={pid} -b system -b main -d -s nativeloader:D | grep -F {JAR}")
logs = Path(sys.argv[1])
if contract(reference) != contract((logs / "managed.stderr").read_text()):
    raise RuntimeError("different namespace configuration")
if (logs / "managed.stdout").read_text().splitlines().count(
        "framework: standalone connectivity class loader verified") != 1:
    raise RuntimeError("missing hosted class ownership proof")
print("Matched namespace properties, isolated JAR role and JNI caller")
