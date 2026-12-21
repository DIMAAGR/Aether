#!/usr/bin/env python3
"""Static single-owner oracle (ADR 080 and ADR 081, AET-156).

For every Aether-built library a production process role publishes, list the
exported dynamic symbols that an original library of the same profile also
exports, or another Aether integration of the same role exports strongly.
Bionic binds an import to the first definition in the global group,
so two exported definitions of one symbol give the process two owners of the
state behind it (the AET-153 crash). Exit 1 when any production role has an
overlap, unless --baseline only records the current state.

It also closes the imports of each role: every strong import of a library the
role publishes must resolve to an original library or to a library of the same
role. Removing a definition the pinned SystemServer JNI still imports
(binderFrameworkEnv on build 51) fails here, before any session.

Versioned symbols are compared by base name as conservative candidates;
this does not resolve the actual linker namespace or ABI. Internal-linkage
copies (.inc files) are invisible here; the run-time registration inventory
is still required.
"""
import argparse
import json
import subprocess
import sys
from pathlib import Path

# Symbols every JNI library may define without owning shared state.
NEUTRAL = {"JNI_OnLoad", "JNI_OnUnload", "_init", "_fini", "__bss_start", "_end", "_edata"}

# The shell installer is not a role here: it does not load libandroid_runtime,
# so its self-contained Binder pool is the only owner in that process (I5).
# Production roles after AET-156 lot B: the canonical integrations of
# src/subsystems/android/runtime (target/android-runtime) plus the libraries
# still built in the laboratory tree (target/differential/framework-probe).
RUNTIME = "target/android-runtime"
PROBE = "target/differential/framework-probe"
ROLES = {
    # Public SystemServer after I2b: startReg in the Binder integration and a
    # libandroid_servers without runtime copies, shared by the visual server.
    "system_server": [
        f"{RUNTIME}/libaether_runtime_server.so",
        f"{RUNTIME}/libaether_runtime_queue.so",
        f"{RUNTIME}/libaether_runtime_assets.so",
        f"{PROBE}/libaether_system_server_process_cpuset.so",
        f"{PROBE}/libaether_alarm_session.so",
        "target/m05-window-manager/layer-profile/" +
        Path(__file__).with_name("audio-policy-canonical-jni.lock").read_text().split()[1],
    ],
    "app": [
        f"{RUNTIME}/libaether_runtime_activity.so",
        f"{RUNTIME}/libaether_runtime_queue.so",
        f"{RUNTIME}/libaether_runtime_assets.so",
        f"{RUNTIME}/libaether_runtime_classloader.so",
    ],
    "visual_app": [
        f"{RUNTIME}/libaether_runtime_visual.so",
        f"{RUNTIME}/libaether_runtime_assets.so",
        f"{RUNTIME}/libaether_runtime_classloader.so",
        f"{PROBE}/libaether_framework_process.so",
    ],
}

# Pinned libraries the roles publish next to the integrations. They are checked
# for unresolved imports only: their own exports are the subject of I2b.
CONSUMERS = {
    "system_server": [],
    "app": [],
    "visual_app": [],
}


def nm_output(nm, library, *flags):
    try:
        return subprocess.run([nm, "-D", *flags, library], check=True,
                              capture_output=True, text=True).stdout
    except subprocess.CalledProcessError as error:
        sys.stderr.write(error.stderr or "")
        raise


def base(symbol):
    return symbol.split("@", 1)[0]


def symbols(nm, library, *flags):
    return {base(line) for line in nm_output(nm, library, *flags, "--format=just-symbols").split()}


def strong_imports(nm, library):
    output = nm_output(nm, library, "--undefined-only")
    # Weak imports ("w"/"v") may stay unresolved by design.
    return {base(fields[-1]) for line in output.splitlines()
            if (fields := line.split()) and fields[0] == "U"}


def strong(nm, library):
    """Exports with one definition per object: code, data, bss, read-only.

    Weak and unique symbols (template instances, typeinfo, inline statics) are
    bound by Bionic to their first definition, so they never get two owners.
    """
    output = nm_output(nm, library, "--defined-only")
    return {base(fields[2]) for line in output.splitlines()
            if len(fields := line.split()) == 3 and fields[1] in "TDBR"
            and base(fields[2]) not in NEUTRAL}


def exported(nm, library):
    return symbols(nm, library, "--defined-only") - NEUTRAL


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--nm", type=Path, required=True, help="llvm-nm of the pinned NDK")
    parser.add_argument("--root", type=Path, default=Path("."), help="repository root")
    parser.add_argument("--system", type=Path, required=True, help="profile lib64 with the original libraries")
    parser.add_argument("--resolve", type=Path, action="append", default=[],
                        help="extra directory of original libraries for import closure (bionic, ART)")
    parser.add_argument("--baseline", action="store_true", help="record without failing")
    args = parser.parse_args(argv)

    integrations = {(args.root / name).resolve() for role, names in ROLES.items()
                    for name in names + CONSUMERS[role]}

    def original(library):
        resolved = library.resolve()
        return (not library.name.startswith("libaether_")
                and not resolved.name.startswith("libaether_") and resolved not in integrations)

    for directory in (args.system, *args.resolve):
        if not directory.is_dir():
            parser.error(f"missing reference directory: {directory}")
    originals = {library.name: exported(args.nm, library)
                 for library in sorted(args.system.glob("*.so")) if original(library)}
    if not originals:
        parser.error("no original libraries in the system profile")

    resolvable = set().union(*originals.values())
    for directory in args.resolve:
        for library in sorted(directory.rglob("*.so")):
            if original(library):
                resolvable |= symbols(args.nm, library, "--defined-only")

    failed = False
    for role, names in ROLES.items():
        published = [args.root / name for name in names + CONSUMERS[role]]
        present = [path for path in published if path.is_file()]
        defined = set().union(*(symbols(args.nm, path, "--defined-only") for path in present))
        for path in present:
            missing = sorted(strong_imports(args.nm, path) - resolvable - defined)
            failed |= bool(missing)
            print(json.dumps({
                "role": role,
                "library": str(path.relative_to(args.root)),
                "unresolved": len(missing),
                "sample": missing[:5],
            }, sort_keys=True))
        strong_definitions = {path: strong(args.nm, path) for path in present
                              if str(path.relative_to(args.root)) in names}
        for name in names:
            path = args.root / name
            if not path.is_file():
                print(json.dumps({"role": role, "library": name, "status": "missing"}))
                failed = True
                continue
            own = exported(args.nm, path)
            owned = strong_definitions[path]
            owners = {
                original: sorted(owned & symbols)
                for original, symbols in originals.items()
                if owned & symbols
            }
            owners.update({"role:" + str(other.relative_to(args.root)): sorted(owned & definitions)
                           for other, definitions in strong_definitions.items()
                           if other != path and owned & definitions})
            count = sum(len(v) for v in owners.values())
            weak = sum(len((own - owned) & symbols) for symbols in originals.values())
            failed |= count > 0
            print(json.dumps({
                "role": role,
                "library": name,
                "exported": len(own),
                "duplicated": count,
                "weak_shared": weak,
                "owners": {k: {"count": len(v), "sample": v[:5]} for k, v in owners.items()},
            }, sort_keys=True))
    return 0 if args.baseline or not failed else 1


if __name__ == "__main__":
    sys.exit(main())
