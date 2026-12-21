import concurrent.futures
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

db = json.loads(Path("index.json").read_text())


def get(n):
    r = db[n]
    name = r["apkName"]
    assert re.fullmatch(r"[A-Za-z0-9._-]+\.apk", name)
    f = Path(n + ".apk")
    tmp = f.with_suffix("." + str(os.getpid()) + ".part")
    if f.exists():
        return
    if shutil.disk_usage(".").free < 8 * 1024**3:
        raise OSError("Pouco espaço livre")

    def valid(path):
        with path.open("rb") as h:
            return (
                path.stat().st_size == r["size"]
                and hashlib.file_digest(h, "sha256").hexdigest() == r["hash"]
            )

    bases = [
        "https://f-droid.org/repo/",
        "https://ftp.fau.de/fdroid/repo/",
        "https://mirror.cyberbits.eu/fdroid/repo/",
    ]
    for base in sorted(bases, key=lambda b: os.getenv("FIRST", "f-droid.org") not in b):
        rc = subprocess.call(
            [
                "curl",
                "--proto",
                "=https",
                "--proto-redir",
                "=https",
                "--connect-timeout",
                "10",
                "--max-time",
                "350",
                "--max-filesize",
                str(r["size"]),
                "-fsSL",
                base + name,
                "-o",
                str(tmp),
            ]
        )
        if rc == 0 and valid(tmp):
            tmp.replace(f)
            print(n, r["size"], base, flush=True)
            return
        tmp.unlink(missing_ok=True)
    raise OSError("APK indisponível ou SHA-256 divergente: " + n)


with concurrent.futures.ThreadPoolExecutor(int(os.getenv("JOBS", "3"))) as pool:
    list(pool.map(get, sys.argv[1:] or list(db)))
