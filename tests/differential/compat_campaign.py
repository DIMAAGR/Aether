"""AET-062/070/118: sequential inventory. A static pass never authorizes a worker."""
import json
from pathlib import Path
import re
import subprocess
import sys
import uuid
import zipfile
from functools import lru_cache

from compat_sources import APPS, CACHE, FOSS, ROOT, TOOLS, aosp, catalog, checked, fdroid, system
sys.path.insert(0, str(ROOT / "tests/support"))
from batch import Blocked, Case, run

image = lru_cache(maxsize=1)(system)
index = lru_cache(maxsize=1)(catalog)


def capture(path, step, command, timeout=60, codes=(0,)):
    with (path / (step + ".stderr.log")).open("wb") as err, (path / (step + ".stdout.log")).open("wb") as out:
        result = subprocess.run(command, stdout=out, stderr=err, timeout=timeout)
    (path / (step + ".status.log")).write_text(str(result.returncode))
    if result.returncode not in codes:
        result.check_returncode()
    return (path / (step + ".stdout.log")).read_text(errors="replace")


def inspect(path, name):
    path.mkdir()
    try:
        apk, record = fdroid(name, index()) if name in FOSS else aosp(name, image())
    except FileNotFoundError as exc:
        if "absent from pinned" in str(exc):
            raise Blocked(str(exc)) from exc
        raise
    record.update(name=name, bytes=apk.stat().st_size, admission="untested", inspected=False)
    status = path / "fixture.json"
    status.write_text(json.dumps(record, indent=2))
    output = capture(path, "apksigner", [TOOLS / "apksigner", "verify", "--verbose", "--print-certs",
                                        "--min-sdk-version", "35", "--max-sdk-version", "35", apk])
    signers = re.findall(r"^Signer #\d+ certificate SHA-256 digest: ([a-f0-9]{64})$", output, re.M)
    checked(signers and sorted(signers) == sorted(record.get("cert", signers)), "certificate mismatch")
    badging = capture(path, "aapt2", [TOOLS / "aapt2", "dump", "badging", apk])
    package, code, version = re.search(r"^package: name='([^']+)' versionCode='(\d+)' versionName='([^']*)'", badging, re.M).groups()
    if name in FOSS:
        checked(name == package and int(code) == record["versionCode"], "package/version mismatch")
    def fields(key):
        return re.findall("^" + key + r":(?: name=)?'([^']+)'", badging, re.M)
    with zipfile.ZipFile(apk) as archive:
        abis = sorted({p.split("/")[1] for p in archive.namelist() if p.startswith("lib/") and p.endswith(".so")})
        dex = [p for p in archive.namelist() if re.fullmatch(r"classes\d*\.dex", p)]
    record.update(package=package, versionCode=int(code), version=version, cert=signers,
                  minSdk=fields("minSdkVersion") or fields("sdkVersion"), targetSdk=fields("targetSdkVersion"),
                  abi=abis, dex=dex, activity=fields("launchable-activity"),
                  deps=[line for line in badging.splitlines() if line.startswith(("uses-", "feature-group:", "native-code:"))],
                  inspected=True)
    status.write_text(json.dumps(record, indent=2))
    # Doctor is read-only. Absence of blockers here is never a grant.
    cli = ROOT / "target/release/aether"
    diagnostic = capture(path, "doctor", [cli, "doctor", apk], 45, (0, 3, 7))
    record["doctor"] = diagnostic.strip().splitlines()[-1]
    record["checks"] = diagnostic.splitlines()[:-2]
    capture(path, "check", [cli, "install", "--check", apk], 45, (0, 3))
    reason = (path / "check.stderr.log").read_text().strip()
    checked((path / "check.status.log").read_text() == "3" and "perfil visual" in reason,
            "unexpected policy, needs AET-062 review")
    record["admission"] = "blocked AET-062"
    record["reason"] = reason
    status.write_text(json.dumps(record, ensure_ascii=False, indent=2))


def admission(path, name):
    record = json.loads((path.parent / name / "fixture.json").read_text())
    if record["admission"] == "blocked AET-062":
        raise Blocked(record["reason"])
    raise RuntimeError("new policy requires explicit scope review")


def main():
    CACHE.mkdir(parents=True, exist_ok=True)
    directory = ROOT / "target/differential" / ("m05-suite-" + uuid.uuid4().hex[:10])
    plan = []
    requested = sys.argv[1:] or APPS + FOSS
    for name in requested:
        checked(name in FOSS + APPS, "unknown package")
        plan.append([Case(name, "F-Droid" if name in FOSS else "AOSP", name + " · inventário e recusa",
                          lambda p, n=name: inspect(p, n))])
        plan.append([Case(name + "-admission", "AET-062", name + " · elegibilidade",
                          lambda p, n=name: admission(p, n), (name,))])
    return run(plan, directory, workers=1)


if __name__ == "__main__":
    sys.exit(main())
