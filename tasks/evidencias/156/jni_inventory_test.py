import unittest
from jni_inventory import OUTSIDE, inventory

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


if __name__ == "__main__":
    unittest.main()
