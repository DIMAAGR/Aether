import unittest

from lifecycle_reference import validate


class Lifecycle(unittest.TestCase):
    def test_task_identity_and_return(self):
        order = ("a.create a.start a.resume a.frame a.pause b.create b.start b.resume b.frame "
                 "a.stop a.save b.pause! a.restart a.start a.resume b.stop! b.destroy! "
                 "a.pause! a.stop! a.destroy!")
        def trace(sequence):
            return "INSTRUMENTATION_RESULT: events=" + "|".join(
                f"{name.rstrip('!')},27,27,15,{str(name.endswith('!')).lower()}"
                for name in sequence.split()) + "\nINSTRUMENTATION_CODE: -1\n"
        validate(trace(order))
        for bad in (order.replace("a.restart", "a.create"), order.replace("a.save", ""),
                    order.replace("b.frame", ""), order.replace("a.stop a.save", "a.save a.stop"),
                    order.replace("a.pause b.create", "b.create a.pause"), order.replace("b.stop!", "b.stop")):
            with self.assertRaises(ValueError):
                validate(trace(bad))
        for identity in ["28,28,15", "27,28,15", "27,27,16"]:
            with self.assertRaises(ValueError):
                validate(trace(order).replace("27,27,15", identity, 1))
