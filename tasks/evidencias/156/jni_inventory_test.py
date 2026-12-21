import unittest
from copy import deepcopy
from jni_inventory import (BINDER_CONTEXT, OUTSIDE, REDUNDANT_HELPERS, REMOVED_ORIGINAL_METHODS, RETAINED_SERVER_METHODS,
                           SERVER_CONTEXT, LAUNCHER_PROCESS_METHODS, compare, inventory, verify_launcher_order, verify_debug_memory, compare_debug_memory)

BINDER = "void android.os.Binder.init()"
QUEUE = "long android.os.MessageQueue.nativeInit()"


def line(event, pid=42, tid=42):
    return f"12-21 06:00:00.000 {pid} {tid} I own-art: {event}"


def entry(method, pid=42, tid=42):
    return line("jni_internal.cc:2678 [Registering JNI native method " + method + "]", pid, tid)


def call(library, tid=42):
    return line(f'java_vm_ext.cc:1114 [Calling JNI_OnLoad in "{library}"]', tid=tid)


def returned(library, tid=42, status="successfully"):
    return line(f'java_vm_ext.cc:1140 [Returned {status} from JNI_OnLoad in "{library}"]', tid=tid)


class InventoryTest(unittest.TestCase):
    def test_attempts_and_thread_local_contexts(self):
        data = inventory("\n".join([entry(BINDER), call("first.so"), entry(QUEUE), entry(BINDER),
                                   call("second.so", tid=43), entry(BINDER, tid=43),
                                   returned("second.so", tid=43), returned("first.so")]), 42)
        self.assertEqual(data["attempts"], 4)
        self.assertEqual(data["unique_methods"], 2)
        self.assertEqual(data["repeat_attempts"], 2)
        self.assertEqual(data["multi_context_methods"], 1)
        self.assertEqual(data["method_contexts"][BINDER], {OUTSIDE: 1, "first.so": 1, "second.so": 1})
        self.assertEqual(data["jni_on_load_calls"], 2)

    def test_missing_truncated_or_foreign(self):
        for lines in ([], [entry(BINDER)], [entry(BINDER), entry(QUEUE)[:-1]],
                      [entry(BINDER), entry(QUEUE,pid=43)], [entry(BINDER), entry(QUEUE)],
                      [call("first.so"), entry(BINDER), entry(QUEUE)],
                      [call("first.so"), entry(BINDER), entry(QUEUE), returned("other.so")],
                      [call("first.so"), entry(BINDER), entry(QUEUE), returned("first.so",tid=9)],
                      [call("first.so"), entry(BINDER), entry(QUEUE), returned("first.so",status="failure")]):
            with self.assertRaises(ValueError):
                inventory("\n".join(lines), 42)


    def test_own_debug_memory_report(self):
        row = "headless: debug-memory pid=42 count=26 total_kb=8192 short_rejected=true own_ok=true pss_kb=0 private_dirty_kb=0"
        self.assertEqual(verify_debug_memory(row, 42)["pss_kb"], 0)
        self.assertTrue(verify_debug_memory(row, 42)["own_ok"])
        self.assertFalse(verify_debug_memory(row.replace("own_ok=true", "own_ok=false"), 42)["own_ok"])
        for wrong in ("", row + "\n" + row, row.replace("pid=42", "pid=43"),
                      row.replace("count=26", "count=25"), row.replace("total_kb=8192", "total_kb=0"),
                      row.replace("short_rejected=true", "short_rejected=false"), row.replace("pss_kb=0", "pss_kb=-1")):
            with self.assertRaises(ValueError):
                verify_debug_memory(wrong, 42)

    def test_compare_debug_memory_does_not_infer_pss_from_failure(self):
        before = dict(pid=1, count=26, total_kb=8192, short_rejected=True, own_ok=False,
                      pss_kb=0, private_dirty_kb=0)
        after = dict(before, pid=2)
        self.assertFalse(compare_debug_memory(before, after)["own_ok"])
        for update in (dict(own_ok=True), dict(total_kb=16384), dict(short_rejected=False), dict(pss_kb=1)):
            with self.assertRaises(ValueError):
                compare_debug_memory(before, dict(after, **update))

    def test_launcher_process_order(self):
        methods = sorted(LAUNCHER_PROCESS_METHODS)
        original = [entry(name) for name in methods]
        lines = [call(BINDER_CONTEXT), entry(BINDER), entry(QUEUE), *original,
                 returned(BINDER_CONTEXT), *original]
        text = "\n".join(lines)
        report = inventory(text, 42)
        self.assertEqual(verify_launcher_order(text, 42, report)["process_methods"], 7)
        for wrong in ([*original, call(BINDER_CONTEXT), entry(BINDER), entry(QUEUE),
                       *original, returned(BINDER_CONTEXT)],
                      [call(BINDER_CONTEXT), entry(BINDER), entry(QUEUE), *original,
                       returned(BINDER_CONTEXT), *original[:-1]],
                      [call(BINDER_CONTEXT), entry(BINDER), entry(QUEUE), *original,
                       returned(BINDER_CONTEXT), *original[:-1], entry(methods[-1], tid=43)]):
            text = "\n".join(wrong)
            with self.assertRaises(ValueError):
                verify_launcher_order(text, 42, inventory(text, 42))

    def test_canonical_reduction_requires_same_methods_and_overrides(self):
        removed = {"void " + name + "()" for name in REMOVED_ORIGINAL_METHODS}
        retained = {"void " + name + "()": {SERVER_CONTEXT: 1} for name in RETAINED_SERVER_METHODS}
        previous_contexts = {**retained, **{name: {BINDER_CONTEXT: 1, SERVER_CONTEXT: 1} for name in removed}}
        current_contexts = {**retained, **{name: {BINDER_CONTEXT: 1} for name in removed}}
        baseline = {"activity-probe": {"unique_methods": 1}, "managed": {
            "method_attempts": {name: sum(value.values()) for name, value in previous_contexts.items()},
            "method_contexts": previous_contexts, "context_attempts": {name: 1 for name in REDUNDANT_HELPERS},
            "jni_on_load_calls": 4, "repeat_attempts": len(removed), "multi_context_methods": len(removed),
            "attempts": len(retained)+2*len(removed), "unique_methods": len(retained)+len(removed)}}
        candidate = {"activity-probe": {"unique_methods": 1}, "managed": {
            "method_attempts": {name: sum(value.values()) for name, value in current_contexts.items()},
            "method_contexts": current_contexts, "context_attempts": {BINDER_CONTEXT: 1},
            "jni_on_load_calls": 1, "repeat_attempts": 0, "multi_context_methods": 0,
            "attempts": len(retained)+len(removed), "unique_methods": len(retained)+len(removed)}}
        self.assertEqual(compare(baseline, candidate)["removed_repeat_attempts"], len(removed))
        for key, update in (("method_attempts", {}), ("context_attempts", baseline["managed"]["context_attempts"]),
                            ("repeat_attempts", len(removed)), ("jni_on_load_calls", 4)):
            wrong = deepcopy(candidate)
            wrong["managed"][key] = update
            with self.assertRaises(ValueError):
                compare(baseline, wrong)
        wrong = deepcopy(candidate)
        wrong["managed"]["method_contexts"].pop(next(iter(retained)))
        with self.assertRaises(ValueError):
            compare(baseline, wrong)
        wrong = deepcopy(candidate)
        wrong["activity-probe"]["unique_methods"] = 0
        with self.assertRaises(ValueError):
            compare(baseline, wrong)


if __name__ == "__main__":
    unittest.main()
