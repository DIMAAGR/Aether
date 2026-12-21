import unittest
from service_inventory import binder, interests, lifecycle


class Inventory(unittest.TestCase):
    def test_interest_neither_requires_nor_implies_publication(self):
        lookup = "binder-interest us=2 pid=9 role=app name=power code=1"
        lines = [lookup, lookup.replace("code=1", "code=2"), lookup.replace("pid=9", "pid=8"),
                 lookup.replace("role=app", "role=other"), "binder-offer us=4 pid=4 name=audio",
                 "binder-first us=9 pid=9 role=app name=audio code=51 since_offer_us=5"]
        calls = interests(lines, 9)
        self.assertEqual([i["app"] for i in calls], [True, True, False, True])
        self.assertEqual({i["name"] for i in calls}, {"power"})
        offer, = binder(lines, 9)
        self.assertEqual(offer["first"][0]["code"], 51)
        for invalid in [lookup, lookup.replace("code=1", "code=3"), lookup + " extra"]:
            with self.assertRaises(ValueError):
                interests([lookup, invalid], 9)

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


class StaticEdges(unittest.TestCase):
    def test_outer_classes_and_unknown_modules(self):
        from service_edges import scan
        data = scan([b"  Class descriptor  : 'Lcom/A$Worker;'",
                     b"1a:   |[1a] com.A$Worker.run:()V",
                     b"1b: 7010 |0000: invoke-direct {v0}, Lcom/B;.<init>:()V",
                     b"1c: 7010 |0001: invoke-interface/range {v0 .. v1}, Landroid/os/Handler;.post:()V",
                     b"  Class descriptor  : 'Lcom/Other;'",
                     b"1e: 7010 |0000: invoke-direct {v0}, Lcom/B;.<init>:()V"], {"com.A", "com.B"})
        self.assertEqual(data["com.A"]["dependencies"], {"com.B": 1})
        self.assertEqual(data["com.A"]["sites"], {"Worker.run": ["android.os.Handler.post"]})
        self.assertFalse(data["com.B"]["defined"])


class Reachability(unittest.TestCase):
    def test_all_roots_and_cycle(self):
        from service_closure import classify
        from pathlib import Path
        import json
        file = Path(__file__).resolve().parents[2] / "tasks/evidencias/125/services-r1.jsonl"
        nodes = list(map(json.loads, file.read_text().splitlines()))
        self.assertEqual(len(nodes), 146)
        self.assertEqual(sum(len(n["dependencies"]) for n in nodes), 223)
        table = {k.rsplit(".", 1)[-1]: v for k,*v in classify(nodes)}
        self.assertEqual(table["PackageManagerService"][2], 1)
        self.assertEqual(table["WindowManagerService"][4], 1)
        self.assertEqual(table["ActivityTaskManagerService"][4], 1)
        self.assertEqual(table["CameraServiceProxy"][0], "eliminavel")
        with self.assertRaises(ValueError):
            list(classify(nodes + nodes[:1]))


if __name__ == "__main__":
    unittest.main(verbosity=2)
