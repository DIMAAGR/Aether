#!/usr/bin/env python3
"""Compare the initial and reopened --artd-verify sessions without starting Android."""
import argparse
import hashlib
from pathlib import Path
import re
import runpy

HERE = Path(__file__).resolve().parent
VDEX = "/data/dalvik-cache/arm64/system@app@ExtShared@ExtShared.apk@classes.vdex"


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def compare(store, first, second):
    require((first / "boot-id").read_bytes() != (second / "boot-id").read_bytes(),
            "expected independent boots")
    records = list((store / "objects").glob("b-*"))
    packages = []
    for logs, initial in ((first, True), (second, False)):
        system = logs / "session/data/system"
        settings = (system / "packages.xml").read_bytes()
        require(settings.startswith(b"ABX\0") and any(
            item.stat().st_size == len(settings) and item.read_bytes() == settings for item in records
        ), f"{logs}: package settings absent from this environment")
        packages.append((system / "packages.list").read_bytes())
        transcript = (logs / "managed.stderr").read_text()
        elapsed = re.findall(r"UpdatePackagesIfNeeded took to complete: (\d+)ms", transcript)
        require(len(elapsed) == 1 and "D SystemServerTiming: StartLockSettingsService" in transcript,
                f"{logs}: incomplete package update")
        require(("[firstBoot]" in transcript) == initial, f"{logs}: unexpected boot mode")
        if initial:
            require("Starting boot dexopt for reason first-boot" in transcript and
                    any("Dexopt result: [packageName = android.ext.shared]" in line and
                        "actualCompilerFilter=verify, status=SKIPPED" in line
                        for line in transcript.splitlines()), "ExtShared was not reused at provisioning")
        else:
            require("Starting boot dexopt" not in transcript and "Dexopt result:" not in transcript,
                    "unchanged environment ran boot dexopt")
        for name in ("maintenance-0", "maintenance-1", "maintenance-restart"):
            lines = (logs / f"{name}.stdout").read_text().splitlines()
            require(lines == [
                f"artd: filter=verify reason=vdex location={VDEX} kind=1",
                "verify: needed=0 vdex=1 location=1 dex=1",
                "speed: needed=1 vdex=1 location=1 dex=1",
                "artd: cancellation sent",
            ], f"{logs}: unexpected ART decision in {name}")
        for generation in (1, 2):
            trace = (logs / f"artd-{generation}.stderr").read_text()
            require(f'openat "{VDEX}" flags=0x0 Ok(' in trace and "syscall pendente" not in trace,
                    f"{logs}: missing VDEX read or interrupted daemon")
        print(f"{logs.name} UpdatePackagesIfNeeded={elapsed[0]}ms "
              f"failed_dexopt={transcript.count('Failed to dexopt [packageName')} ExtShared=vdex")
    require(packages[0] and packages[0] == packages[1], "package list or identities changed")
    print("packages.list sha256", hashlib.sha256(packages[0]).hexdigest())


def policy():
    check = runpy.run_path(str(HERE / "binder-policy.py"))
    with check["authority"]() as (channel, worker):
        for role in ("servicemanager", "system_server", "shell", "artd"):
            check["expect"](channel, f"u:r:{role}:s0 u:object_r:ctl_interface_start_prop:s0 "
                            "property_service set", int(role == "servicemanager"))
            check["expect"](channel, f"u:r:{role}:s0 u:object_r:artd_service:s0 service_manager add",
                            int(role == "artd"))
    require(worker.returncode == 0, "policy evaluator failed")
    print("policy: only servicemanager may request activation, only artd may register among tested roles")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    for name in ("store", "first", "second"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    compare(args.store, args.first, args.second)
    policy()
