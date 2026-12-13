"""Compare the two pinned resource tables and the actual consumer in the standalone JAR."""
from pathlib import Path
import hashlib
import re
import runpy
import subprocess
import sys

HERE = Path(__file__).resolve().parent
fixture = runpy.run_path(str(HERE.parent / "fixtures/aosp-profile/connectivity.py"))
profile = fixture["PROFILE"]
tools = profile["TOOLS"]
avd = Path(sys.argv[1])
jar = Path(sys.argv[2])


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def table(path):
    dump = subprocess.check_output([tools / "aapt2", "dump", "resources", path], text=True)
    entries = re.findall(r"^    resource (0x[\da-f]+) (\S+).*?$", dump, re.M)
    require(len(entries) == len(dict(entries)) == 54, "resource inventory changed")
    return entries, [line for line in dump.splitlines() if line.startswith("      () ")]


require(hashlib.sha256(avd.read_bytes()).hexdigest() ==
        "7a3f666083df6b9ea45db99ab5f03cdc92c11c9e6aa00f984dcfe6943e416e4c", "unexpected AVD APK")
require(hashlib.sha256(jar.read_bytes()).hexdigest() ==
        "8b3c8273f3ee72fec006e1a6c1bc84336930a47cc282dd1fe281f98fa535283f", "unexpected JAR")
subprocess.run([tools / "apksigner", "verify", "--print-certs", avd], check=True)
entries, defaults = table(fixture["build"]())
require((entries, defaults) == table(avd), "different names, IDs or default value headers")
print(f"{len(entries)} matching IDs and names, {len(defaults)} matching default headers")
# Stream dexdump. Only the first three resource reads in the constructor are in scope.
with subprocess.Popen([tools / "dexdump", "-d", jar], stdout=subprocess.PIPE, encoding="latin1") as proc:
    reads = []
    constructor = False
    pending = None
    for line in proc.stdout:
        if "|[" in line:
            constructor = "android.net.connectivity.com.android.server.ConnectivityService.<init>:" in line
            pending = None
        if not constructor:
            continue
        if pending:
            require("Landroid/content/res/Resources;.get" in line, "unexpected consumer")
            reads.append((dict(entries)[pending], line.split("Resources;.")[1].split(":")[0]))
            pending = None
        match = re.search(r"// #(7f[0-9a-f]{6})$", line)
        if match and len(reads) < 3:
            pending = "0x" + match[1]
    require(proc.wait() == 0, "dexdump failed")
print(reads)
require(reads == [("bool/config_cellular_radio_timesharing_capable", "getBoolean"),
                  ("integer/config_networkWakeupPacketMark", "getInteger"),
                  ("integer/config_networkWakeupPacketMask", "getInteger")], "wrong resource reads")
