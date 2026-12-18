#!/usr/bin/env python3
"""Static single-owner oracle (ADR 080 and ADR 081, AET-156).

For every Aether-built library a production process role publishes, list the
exported dynamic symbols that an original library of the same profile also
exports. Bionic binds an import to the first definition in the global group,
so two exported definitions of one symbol give the process two owners of the
state behind it (the AET-153 crash). Exit 1 when any production role has an
overlap, unless --baseline only records the current state.

Internal-linkage copies (.inc files) are invisible here; the run-time native
registration inventory covers them.
"""
import argparse
import json
import subprocess
import sys
from pathlib import Path

# Symbols every JNI library may define without owning shared state.
NEUTRAL = {"JNI_OnLoad", "JNI_OnUnload", "_init", "_fini", "__bss_start", "_end", "_edata"}

# Production roles before AET-156 I1: libraries selected by tests/differential/m03.rs
# for the public SystemServer (server-bootstrap with the AOSP profile), the
# installer and the visual app. I1 replaces this table with android-runtime.lock.
ROLES = {
    "system_server": [
        "libaether_system_server_binder_pool.so",
        "libaether_framework_queue.so",
        "libaether_framework_asset_manager.so",
        "libaether_system_server_process_cpuset.so",
        "libaether_alarm_session.so",
        "libandroid_servers-visual.so",
    ],
    "installer": [
        "libaether_system_server_binder_pool.so",
        "libaether_framework_queue.so",
        "libaether_framework_asset_manager.so",
    ],
    "visual_app": [
        "libaether_visual_worker.so",
        "libaether_framework_asset_manager.so",
        "libaether_classloader.so",
        "libaether_framework_process.so",
    ],
}


def exported(nm, library):
    output = subprocess.run(
        [nm, "-D", "--defined-only", "--format=just-symbols", library],
        check=True, capture_output=True, text=True,
    ).stdout
    return {line for line in output.split() if line not in NEUTRAL}


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--nm", type=Path, required=True, help="llvm-nm of the pinned NDK")
    parser.add_argument("--aether", type=Path, required=True, help="directory of Aether-built libraries")
    parser.add_argument("--system", type=Path, required=True, help="profile lib64 with the original libraries")
    parser.add_argument("--baseline", action="store_true", help="record without failing")
    args = parser.parse_args()

    originals = {}
    for library in sorted(args.system.glob("*.so")):
        if library.name.startswith("libaether_"):
            continue
        try:
            originals[library.name] = exported(args.nm, library)
        except subprocess.CalledProcessError:
            continue

    failed = False
    for role, names in ROLES.items():
        for name in names:
            path = args.aether / name
            if not path.is_file():
                print(json.dumps({"role": role, "library": name, "status": "missing"}))
                failed = True
                continue
            own = exported(args.nm, path)
            owners = {
                original: sorted(own & symbols)
                for original, symbols in originals.items()
                if own & symbols
            }
            count = sum(len(v) for v in owners.values())
            failed |= count > 0
            print(json.dumps({
                "role": role,
                "library": name,
                "exported": len(own),
                "duplicated": count,
                "owners": {k: {"count": len(v), "sample": v[:5]} for k, v in owners.items()},
            }, sort_keys=True))
    return 0 if args.baseline or not failed else 1


if __name__ == "__main__":
    sys.exit(main())
