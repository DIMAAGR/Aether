"""AET-062/070/118: sequential inventory. A static pass never authorizes a worker."""
import argparse
import json
from pathlib import Path
import re
import subprocess
import sys
import uuid
import zipfile
from functools import lru_cache

from compat_sources import APPS, CACHE, FOSS, ROOT, TOOLS, aosp, catalog, checked, digest, fdroid, system
sys.path.insert(0, str(ROOT / "tests/support"))
import suite_store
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


def checkpoint():
    # Evidence can be reused only for the same static tooling, never as a grant.
    files = [Path(__file__), Path(__file__).with_name("compat_sources.py"),
             TOOLS / "aapt2", TOOLS / "apksigner", TOOLS / "lib/apksigner.jar",
             ROOT / "target/release/aether", ROOT / "src/subsystems/android/package/signature/VerifyApk.java"]
    return {file.name: digest(file) for file in files}


def prior_record(previous, name, tools, apk, record):
    if previous is None:
        return None
    case = previous / name
    meta = case / "fixture.json"
    if not meta.is_file():
        return None
    try:
        row = json.loads(meta.read_text())
        if (row.get("tools") != tools or row.get("name") != name
                or row.get("sha256") != record["sha256"] or digest(apk) != record["sha256"]
                or row.get("admission") != "blocked AET-062" or not row.get("inspected")):
            return None
        return row
    except (ValueError, OSError):
        return None


def inspect(path, name, previous, tools):
    path.mkdir()
    try:
        apk, record = fdroid(name, index()) if name in FOSS else aosp(name, image())
    except FileNotFoundError as exc:
        if "absent from pinned" in str(exc):
            raise Blocked(str(exc)) from exc
        raise
    prior = prior_record(previous, name, tools, apk, record)
    if prior:
        (path / "reused.log").write_text(str(previous / name) + "\n")
        (path / "fixture.json").write_text(json.dumps(prior, ensure_ascii=False, indent=2))
        return
    record.update(tools=tools, name=name, bytes=apk.stat().st_size, admission="untested", inspected=False)
    status = path / "fixture.json"
    status.write_text(json.dumps(record, indent=2))
    output = capture(path, "apksigner", [TOOLS / "apksigner", "verify", "--verbose", "--print-certs",
                                        "--min-sdk-version", "35", "--max-sdk-version", "35", apk])
    signers = re.findall(r"^Signer #\d+ certificate SHA-256 digest: ([a-f0-9]{64})$", output, re.M)
    checked(signers and sorted(signers) == sorted(record.get("cert", signers)), "certificate mismatch")
    cli = ROOT / "target/release/aether"
    seal = capture(path, "signature", [cli, "inspect", "--signature", apk])
    checked(sorted(re.findall(r"^signer=(.*)$", seal, re.M)) == sorted(signers)
            and "SHA256=" + record["sha256"] in seal, "Aether signer or artifact mismatch")
    record["scheme"] = re.search(r"scheme=(\S+)", seal)[1]
    record["lineage"] = re.findall(r"^lineage=(.*)$", seal, re.M)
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
    directory = suite_store.destination(ROOT / "target/differential", "aet118", uuid.uuid4().hex[:10])
    plan = []
    parser = argparse.ArgumentParser(allow_abbrev=False)
    parser.add_argument("--resume")
    parser.add_argument("apps", nargs="*")
    args = parser.parse_args()
    previous = None
    if args.resume:
        suffix = args.resume.removeprefix("m05-suite-")
        previous = next((p for p in suite_store.runs(ROOT / "target/differential")
                         if p.name.rsplit("-", 1)[-1] == suffix and suite_store.finished(p)), None)
        if previous is None:
            parser.error("unknown batch")
    tools = checkpoint()
    requested = args.apps or APPS + FOSS
    for name in requested:
        checked(name in FOSS + APPS, "unknown package")
        plan.append([Case(name, "F-Droid" if name in FOSS else "AOSP", name + " · inventário e recusa",
                          lambda p, n=name: inspect(p, n, previous, tools))])
        plan.append([Case(name + "-admission", "AET-062", name + " · elegibilidade",
                          lambda p, n=name: admission(p, n), (name,))])
    return run(plan, directory, workers=1)


if __name__ == "__main__":
    sys.exit(main())
