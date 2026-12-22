#!/usr/bin/env python3
"""Initial r1 mode of every app op (AET-172).

Usage: python3 -I app_ops_table.py AppOpsManager.java app_enums.proto MANIFEST > r1-app-ops.tsv

MANIFEST is `aapt2 dump xmltree --file AndroidManifest.xml` of the pinned
framework-res.apk. Inputs are only read as text. A row is: op, switch op,
default mode, runtime permission or "-", collects notes. An op whose
permission is dangerous follows the grant of that permission, not its default
mode. AppOpsService.shouldCollectNotes is true for a forced op and for a
permission that is dangerous or has the appop flag.
"""
import hashlib
import re
import sys

source, enums, manifest = (open(path, "rb").read() for path in sys.argv[1:4])
java, proto, xml = (data.decode() for data in (source, enums, manifest))
MODES = {"ALLOWED": 0, "IGNORED": 1, "ERRORED": 2, "DEFAULT": 3, "FOREGROUND": 4}
values = {name: int(value) for name, value in re.findall(r"\bAPP_OP_(\w+) = (\d+);", proto)}
ops = {}
for name, value in re.findall(r"static final int OP_(\w+) =\s*([^;]+);", java):
    value = value.strip()
    if value.startswith("AppProtoEnums.APP_OP_"):
        # A name the enum does not declare fails below, if the table uses it.
        ops[name] = values.get(value.removeprefix("AppProtoEnums.APP_OP_"))
count = int(re.search(r"_NUM_OP = (\d+);", java)[1])
start = java.index("sAppOpInfos = new AppOpInfo[]{")
entries = re.split(r"new AppOpInfo\.Builder\(", java[start:java.index("};", start)])[1:]
assert len(entries) == count

dangerous, appop, name = set(), set(), None
for line in xml.splitlines():
    if re.match(r"\s+E: ", line):
        name = "" if re.match(r"\s+E: permission \(", line) else None
    elif name is not None and (hit := re.search(r'android:name\(0x01010003\)="([^"]+)"', line)):
        name = hit[1]
    elif name and (hit := re.search(r"protectionLevel\(0x01010009\)=(?:\(type 0x11\))?(0x[0-9a-f]+|\d+)", line)):
        if int(hit[1], 0) & 0xF == 1:
            dangerous.add(name)
        if int(hit[1], 0) & 0x40:
            appop.add(name)
assert "android.permission.CAMERA" in dangerous and "android.permission.INTERNET" not in dangerous

rows = []
for index, entry in enumerate(entries):
    name = re.match(r"\s*OP_(\w+)", entry)[1]
    op = ops[name] if ops[name] is not None else index
    assert op == index and (ops[name] is not None or name == "NONE" or name.startswith("DEPRECATED")), entry[:60]
    switch = re.search(r"setSwitchCode\(OP_(\w+)\)", entry)
    mode = re.search(r"setDefaultMode\(\s*([^)]*)\)?", entry)
    if mode is None:
        mode = 3  # AppOpInfo.Builder starts at MODE_DEFAULT
    elif mode[1].startswith("getSystemAlertWindowDefault"):
        mode = 3  # not a low RAM device
    else:
        mode = MODES[re.search(r"MODE_(\w+)", mode[1])[1]]
    permission = re.search(r"setPermission\(\s*(?:android\.)?Manifest\.permission\.(\w+)", entry)
    permission = f"android.permission.{permission[1]}" if permission else None
    collect = "setForceCollectNotes(true)" in entry or permission in dangerous | appop
    runtime = permission if permission in dangerous else "-"
    rows.append((op, ops[switch[1]] if switch else op, mode, runtime, int(collect)))
for data in (source, enums, manifest):
    print("#", hashlib.sha256(data).hexdigest())
for row in rows:
    print(*row, sep="\t")
