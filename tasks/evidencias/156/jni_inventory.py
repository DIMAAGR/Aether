"""Observe ART r1's verbose JNI registration attempts in two owned VM logs."""
from collections import Counter, defaultdict
import json
import re

PREFIX = "[Registering JNI native method "
METHOD = re.compile(r"^\S+ ([\w.$]+)\.([^\s(]+)\(.*\)$")
HEADER = re.compile(r"^\d{2}-\d{2}\s+\d{2}:\d{2}:\d{2}\.\d+\s+(\d+)\s+(\d+)\s+I\s+[^:]+: (.+)$")
ONLOAD = re.compile(r'\[(Calling|Returned successfully|Returned failure) (?:from )?JNI_OnLoad in "([^"]+)"\]$')
OUTSIDE = "outside JNI_OnLoad"


def inventory(text, pid):
    methods = Counter()
    classes = Counter()
    contexts = Counter()
    method_contexts = defaultdict(Counter)
    stacks = defaultdict(list)
    calls = returns = unregisters = 0
    for line in text.splitlines():
        if not any(marker in line for marker in (PREFIX, "[Calling JNI_OnLoad in ",
                   "[Returned successfully from JNI_OnLoad in ", "[Returned failure from JNI_OnLoad in ",
                   "[Unregistering JNI native methods for ")):
            continue
        header = HEADER.fullmatch(line)
        if not header or int(header[1]) != pid:
            raise ValueError("malformed or foreign ART event")
        thread, message = int(header[2]), header[3]
        stack = stacks[thread]
        if PREFIX in message:
            entry = message.split(PREFIX, 1)[1]
            if not entry.endswith("]") or not (method := METHOD.fullmatch(entry[:-1])):
                raise ValueError("malformed ART registration event")
            name = entry[:-1]
            context = stack[-1] if stack else OUTSIDE
            methods[name] += 1
            classes[method[1]] += 1
            contexts[context] += 1
            method_contexts[name][context] += 1
        elif "[Unregistering JNI native methods for " in message:
            unregisters += 1
        else:
            marker = ONLOAD.search(message)
            if marker is None:
                raise ValueError("malformed JNI_OnLoad marker")
            action, library = marker.groups()
            if action == "Calling":
                stack.append(library)
                calls += 1
            else:
                if not stack or stack.pop() != library:
                    raise ValueError("unmatched JNI_OnLoad return")
                if action == "Returned failure":
                    raise ValueError("JNI_OnLoad reported failure")
                returns += 1
    if not {"android.os.Binder", "android.os.MessageQueue"} <= classes.keys():
        raise ValueError("missing expected ART registration anchors")
    if not calls or calls != returns or any(stacks.values()):
        raise ValueError("incomplete JNI_OnLoad context")
    return dict(attempts=sum(methods.values()), unique_methods=len(methods),
                repeat_attempts=sum(n - 1 for n in methods.values()),
                repeated_methods=sum(n > 1 for n in methods.values()),
                multi_context_methods=sum(len(row) > 1 for row in method_contexts.values()),
                classes=len(classes), jni_on_load_calls=calls, jni_on_load_successes=returns,
                unregisters=unregisters, class_attempts=dict(sorted(classes.items())),
                context_attempts=dict(sorted(contexts.items())),
                method_attempts=dict(sorted(methods.items())),
                method_contexts={name: dict(sorted(row.items())) for name, row in sorted(method_contexts.items())})


def collect(logs, destination):
    events = [json.loads(line) for line in (logs / "activation.jsonl").read_text().splitlines()]
    result = {}
    for role in ("managed", "activity-probe"):
        pid, = [row["pid"] for row in events if row["event"] == f"worker.{role}.started"]
        result[role] = inventory((logs / f"{role}.stderr").read_text(), pid)
    destination.write_text(json.dumps(result, indent=2) + "\n")
    return {role: {key: item[key] for key in ("attempts", "unique_methods", "repeat_attempts",
                   "repeated_methods", "multi_context_methods", "classes",
                   "jni_on_load_calls", "jni_on_load_successes", "unregisters")}
            for role, item in result.items()}

BINDER_CONTEXT = "/system/lib64/libaether_framework_binder.so"
SERVER_CONTEXT = "/system/lib64/libandroid_servers.so"
REDUNDANT_HELPERS = {"/system/lib64/libaether_framework_asset_manager.so",
                     "/system/lib64/libaether_framework_queue.so",
                     "/system/lib64/libaether_classloader.so"}
REMOVED_ORIGINAL_METHODS = {
    "android.os.Debug.getMemInfo", "android.os.Debug.getMemoryInfo",
    "android.os.Process.readProcLines", "android.os.Process.readProcFile",
    "android.os.Process.freezeCgroupUid", "android.os.Process.getPids",
    "android.os.Process.getPidsForCommands",
    "android.hardware.OverlayProperties.nGetDestructor",
    "android.hardware.OverlayProperties.nIsCombinationSupported",
    "android.hardware.OverlayProperties.nSupportMixedColorSpaces",
    "android.hardware.OverlayProperties.nWriteOverlayPropertiesToParcel",
    "android.hardware.OverlayProperties.nReadOverlayPropertiesFromParcel",
    "android.hardware.OverlayProperties.nCreateDefault",
}
RETAINED_SERVER_METHODS = {
    "android.os.Process.getFreeMemory", "android.os.Process.getTotalMemory", "com.android.internal.os.Zygote.nativeSupportsMemoryTagging",
    "com.android.internal.os.Zygote.nativeSupportsTaggedPointers",
    "com.android.server.stats.pull.StatsPullAtomService.initializeNativePullers",
}


def compare(before, after):
    """The canonical managed recut must retain every observed registered method."""
    if before["activity-probe"] != after["activity-probe"]:
        raise ValueError("historical app JNI registration inventory changed")
    previous, current = before["managed"], after["managed"]
    for report in (previous, current):
        methods, contexts = report["method_attempts"], report["method_contexts"]
        if methods.keys() != contexts.keys() or any(sum(contexts[name].values()) != attempts
                                                       for name, attempts in methods.items()):
            raise ValueError("method and registration-context inventories differ")
    missing = previous["method_attempts"].keys() - current["method_attempts"].keys()
    added = current["method_attempts"].keys() - previous["method_attempts"].keys()
    if missing or added:
        raise ValueError(f"managed unique methods changed: missing={len(missing)} {sorted(missing)[:5]}, "
                         f"added={len(added)} {sorted(added)[:5]}")
    if not REDUNDANT_HELPERS <= previous["context_attempts"].keys() or REDUNDANT_HELPERS & current["context_attempts"].keys():
        raise ValueError("canonical helper loading differs")
    if previous["jni_on_load_calls"] - current["jni_on_load_calls"] != len(REDUNDANT_HELPERS):
        raise ValueError("unexpected JNI_OnLoad count difference")
    old_server = {name for name, contexts in previous["method_contexts"].items() if SERVER_CONTEXT in contexts}
    new_server = {name for name, contexts in current["method_contexts"].items() if SERVER_CONTEXT in contexts}
    removed = old_server - new_server
    if not removed or new_server - old_server or any(BINDER_CONTEXT not in current["method_contexts"][name]
                                                    for name in removed):
        raise ValueError("server registration reduction did not retain original context")
    removed_names = {name.split(" ", 1)[1].split("(", 1)[0] for name in removed}
    if not REMOVED_ORIGINAL_METHODS <= removed_names:
        raise ValueError(f"remaining original duplicate methods: {sorted(REMOVED_ORIGINAL_METHODS-removed_names)}")
    retained = {name.split(" ", 1)[1].split("(", 1)[0] for name in new_server}
    if not RETAINED_SERVER_METHODS <= retained:
        raise ValueError(f"missing hosted server overrides: {sorted(RETAINED_SERVER_METHODS-retained)}")
    reduction = previous["repeat_attempts"] - current["repeat_attempts"]
    if reduction <= 0 or current["multi_context_methods"] >= previous["multi_context_methods"]:
        raise ValueError("expected reduction in repeated registrations absent")
    return dict(removed_server_context_methods=len(removed), removed_repeat_attempts=reduction,
                before_attempts=previous["attempts"], after_attempts=current["attempts"],
                before_multi_context_methods=previous["multi_context_methods"],
                after_multi_context_methods=current["multi_context_methods"],
                managed_unique_methods=current["unique_methods"], app_unique_methods=after["activity-probe"]["unique_methods"])

LAUNCHER_PROCESS_METHODS = {
    "int android.os.Process.getThreadPriority(int)",
    "void android.os.Process.setArgV0Native(java.lang.String)",
    "void android.os.Process.setCanSelfBackground(boolean)",
    "void android.os.Process.setThreadGroup(int, int)",
    "void android.os.Process.setThreadGroupAndCpuset(int, int)",
    "void android.os.Process.setThreadPriority(int)",
    "void android.os.Process.setThreadPriority(int, int)",
}


def verify_launcher_order(text, pid, report):
    """Require one original registration and one launcher override after OnLoad."""
    for method in LAUNCHER_PROCESS_METHODS:
        if report["method_contexts"].get(method) != {BINDER_CONTEXT: 1, OUTSIDE: 1}:
            raise ValueError(f"unexpected launcher Process attempts for {method}")
    returned = []
    entries = defaultdict(list)
    for index, line in enumerate(text.splitlines()):
        header = HEADER.fullmatch(line)
        if not header or int(header[1]) != pid:
            continue  # inventory() has already validated every relevant ART event
        thread, message = int(header[2]), header[3]
        marker = ONLOAD.search(message)
        if marker and marker.groups() == ("Returned successfully", BINDER_CONTEXT):
            returned.append((index, thread))
        if PREFIX in message:
            method = message.split(PREFIX, 1)[1][:-1]
            if method in LAUNCHER_PROCESS_METHODS:
                entries[method].append((index, thread))
    if len(returned) != 1:
        raise ValueError("missing unique canonical runtime JNI_OnLoad return")
    boundary, thread = returned[0]
    for method in LAUNCHER_PROCESS_METHODS:
        rows = entries[method]
        if len(rows) != 2 or not rows[0][0] < boundary < rows[1][0] or any(tid != thread for _, tid in rows):
            raise ValueError(f"launcher Process registration order differs: {method}")
    return dict(process_methods=len(LAUNCHER_PROCESS_METHODS), original_before_return=True, launcher_after_return=True)


DEBUG_MEMORY = re.compile(r"headless: debug-memory pid=(\d+) count=(\d+) total_kb=(\d+) "
                          r"short_rejected=true own_ok=(true|false) pss_kb=(\d+) private_dirty_kb=(\d+)")


def verify_debug_memory(text, pid):
    rows = [line for line in text.splitlines() if line.startswith("headless: debug-memory")]
    if len(rows) != 1 or not (match := DEBUG_MEMORY.fullmatch(rows[0])):
        raise ValueError("missing unique Debug memory observation")
    owner, count, total, result, pss, dirty = match.groups()
    if int(owner) != pid or int(count) != 26 or int(total) <= 0:
        raise ValueError("unexpected Debug memory observation")
    return dict(pid=pid, count=int(count), total_kb=int(total), short_rejected=True,
                own_ok=result == "true", pss_kb=int(pss), private_dirty_kb=int(dirty))



def compare_debug_memory(before, after):
    keys = ("count", "total_kb", "short_rejected", "own_ok")
    if any(before[key] != after[key] for key in keys):
        raise ValueError("original Debug memory contract changed")
    if not before["own_ok"] and any(report[key] != 0 for report in (before, after)
                                    for key in ("pss_kb", "private_dirty_kb")):
        raise ValueError("failed Debug memory reads must not be treated as measured values")
    return dict(same_total=True, same_short_rejection=True, same_own_result=True,
                own_ok=after["own_ok"])
