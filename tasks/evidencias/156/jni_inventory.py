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
