"""Verify initial provisioning and subsequent reuse by the original UserDataPreparer."""
import argparse
from pathlib import Path
import re
import subprocess

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("store", type=Path)
parser.add_argument("first", type=Path)
parser.add_argument("reopened", type=Path)
args = parser.parse_args()
directories = {"user_de/0", "system_de/0", "system_ce/0", "misc_ce/0"}
# The CE bind has no enumerable parent in the current projection. Do not
# treat /data/user/0 as verified by the hosted framework.
for logs, serial in ((args.first, "-1"), (args.reopened, "0")):
    lines = (logs / "managed.stderr").read_text()
    if any(message in lines for message in ("Destroying user directory", "Failed to set serial number")):
        raise ValueError(f"{logs}: failed user reconciliation")
    found = re.findall(r"UserDataPreparer: Found /data/(\S+) with serial number (-?\d+)", lines)
    for path in sorted(directories):
        if [value for name, value in found if name == path] != [serial]:
            raise ValueError(f"{logs}: unexpected serial history for {path}")
        if (("Serial number missing on /data/" + path + ";") in lines) != (serial == "-1"):
            raise ValueError(f"{logs}: unexpected provisioning for {path}")
    print(logs.name, len(directories), "directories, serial", serial)

for path in sorted(directories):
    inode = args.store / "data" / path
    if inode.is_symlink() or not inode.is_dir():
        raise ValueError(f"unexpected directory {path}")
    value = subprocess.check_output(["xattr", "-px", "aether.android.user.serial", inode])
    if bytes.fromhex(value.decode()) != b"0":
        raise ValueError(f"unexpected inode serial for {path}")
print("four persisted serials checked on the private volume")
