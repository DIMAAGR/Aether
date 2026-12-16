import unittest
from service_inventory import binder, lifecycle


class Inventory(unittest.TestCase):
    def test_service_generations_and_unobserved_offer(self):
        rows = binder(["binder-offer us=10 pid=2 name=activity",
                       "binder-offer us=13 pid=4 name=activity",
                       "binder-first us=17 pid=5 role=shell name=activity code=1 since_offer_us=7"], 9)
        self.assertFalse(rows[0]["first"][0]["app"])
        self.assertEqual(rows[1]["first"], [])
        with self.assertRaises(ValueError):
            binder(["binder-first us=14 pid=9 role=app name=activity code=2 since_offer_us=1"], 9)

    def test_distinct_callback_and_initialization_lanes(self):
        prefix = "12-16 17:20:00.100 7 "
        rows, threads = lifecycle([
            prefix+"7 I SystemServiceManager: Starting com.example.Foo$Lifecycle",
            prefix+"8 V ActivityManagerTiming: OnBootPhase_600_com.example.Foo$Lifecycle took to complete: 0ms",
            prefix+"80 V SystemServerTimingAsync: ssm.onCompletedEventUser-0_{|Unlocked|}_com.example.Foo$Lifecycle took to complete: 3ms",
            prefix+"9 V SystemServerTimingAsync: InitThreadPoolExec:Load took to complete: 10ms",
            "12-16 17:20:00.100 8 8 I SystemServiceManager: Starting com.example.Other"], 7)
        self.assertEqual(list(rows), ["com.example.Foo$Lifecycle"])
        self.assertEqual(rows["com.example.Foo$Lifecycle"]["callbacks"]["OnBootPhase_600"], [[2,8,0]])
        self.assertEqual(rows["com.example.Foo$Lifecycle"]["callbacks"]["ssm.onCompletedEventUser-0_{|Unlocked|}"], [[3,80,3]])
        self.assertEqual(threads[9][0][-1], 10)
