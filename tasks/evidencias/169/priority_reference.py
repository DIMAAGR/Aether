"""G10.3ag: app-UID HandlerThread on the dedicated Android reference."""
import os
import secrets
import sys

from probe_apk import ROOT, batch, instrument, suite_store

SOURCE = ROOT / "tests/fixtures/quickcore/priority"
PACKAGE = "dev.aether.probes.priority"
LOWERED = (1, 9, 10, 13, 16, 19)
# Nice that ART gives to Java priorities 1 to 4.
JAVA = {1: 19, 2: 16, 3: 13, 4: 10}


def add_library(run, tmp):
    lib = tmp / "lib/arm64-v8a/libpriority_child.so"
    lib.parent.mkdir(parents=True)
    run("native", "sh", "-ec", """
. tests/fixtures/ndk.sh
"$ndk_bin/clang" --target=aarch64-linux-android35 -O2 -Wall -Wextra -Werror -fPIC -shared \
    -Wl,-z,now,-z,max-page-size=16384,-soname,libpriority_child.so "$1" -o "$2"
""", "priority", SOURCE / "child.c", lib)
    os.utime(lib, (315619200, 315619200))
    run("library", "sh", "-ec", 'cd "$1"; exec zip -0 -X base.apk lib/arm64-v8a/libpriority_child.so',
        "priority", tmp, env=dict(os.environ, TZ="UTC"))


def validate(output):
    if output.splitlines().count("INSTRUMENTATION_CODE: -1") != 1:
        raise ValueError("incomplete instrumentation")
    states, native = {}, {}
    for line in output.splitlines():
        if not line.startswith("INSTRUMENTATION_RESULT: "):
            continue
        key, data = line.removeprefix("INSTRUMENTATION_RESULT: ").split("=", 1)
        if key in states or key in native:
            raise ValueError("duplicate observation")
        if key.startswith("native"):
            native[key] = tuple(map(int, data.split(",")))
            continue
        uid, tid, nice, java, groups = data.split(",", 4)
        states[key] = int(uid), int(tid), int(nice), int(java), groups
    if set(states) != {"creator", "before", "foreground", "child", "restored", "after",
                       "managed", "managedChild", "managedRestored",
                       "raised", "raisedRestored", "javaRestored",
                       *(f"lowered{nice}" for nice in LOWERED),
                       *(f"loweredRestored{nice}" for nice in LOWERED),
                       *(f"java{level}" for level in JAVA)}:
        raise ValueError("incomplete thread inventory")
    uid, worker, _, _, _ = states["before"]
    expected = {"nativeForeground": -2, "nativeManaged": -2, "nativeRestored": 0,
                **{f"nativeLowered{nice}": nice for nice in LOWERED}}
    if native.keys() != expected.keys():
        raise ValueError("incomplete native samples")
    for key, (child_uid, tid, nice, policy) in native.items():
        if (child_uid != uid or tid <= 0 or tid in (worker, states["creator"][1])
                or nice != expected[key] or policy != 0):
            raise ValueError("unexpected native child priority or identity")
    tids = {states[key][1] for key in ("creator", "before", "child")}
    if (not 10000 <= uid < 20000 or len(tids) != 3 or min(tids) <= 0
            or any(value[0] != uid or not value[4] or not 1 <= value[3] <= 10 for value in states.values())
            or states["before"][2:4] != (0, 5) or states["foreground"][1:4] != (worker, -2, 5)
            or states["managed"][1:4] != (worker, -2, 6)
            or states["managedChild"][1] <= 0 or states["managedChild"][1] in {worker, states["creator"][1]}
            or states["child"][2:4] != (0, 5) or states["managedChild"][2:4] != (-2, 6)
            or states["managedRestored"] != states["before"]
            or states["before"] != states["restored"] or states["creator"] != states["after"]):
        raise ValueError("unexpected priority or thread identity")
    # The whole sample is compared: the request must not move the thread to
    # another control group.
    group = states["before"][4]
    changes = {f"lowered{nice}": (nice, 5) for nice in LOWERED}
    changes.update({f"java{level}": (nice, level) for level, nice in JAVA.items()}, raised=(-2, 5))
    for key, (nice, java) in changes.items():
        if states[key] != (uid, worker, nice, java, group):
            raise ValueError(f"unexpected own-thread change: {key}")
    for key in ("raisedRestored", "javaRestored", *(f"loweredRestored{nice}" for nice in LOWERED)):
        if states[key] != states["before"]:
            raise ValueError(f"own-thread change not restored: {key}")


def collect(path):
    instrument(path, SOURCE, PACKAGE, "PriorityProbe", validate, add_library)


if __name__ == "__main__":
    folder = suite_store.destination(suite_store.ROOT, "aet-169", secrets.token_hex(5))
    case = batch.Case("priority", "AET-169", "HandlerThread foreground no Android", collect)
    status = batch.run([[case]], folder, workers=1)
    sys.exit(status)
