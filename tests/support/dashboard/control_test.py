"""Keep named requests inside the existing test plan and dependency closure."""
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
from request import command


class Control(unittest.TestCase):
    def test_early_close_requires_one_local_hello(self):
        hello = "m06-hello-1234567890"
        case = "early-close-" + hello
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory).resolve()
            volume = root / "target/differential" / hello
            with patch("request.ROOT", root):
                with self.assertRaises(ValueError):
                    command([case])
                volume.mkdir(parents=True)
                self.assertEqual(command([case]), ["visual_cohort.py", "--early-close", hello])
                self.assertEqual(command([hello]), ["visual_cohort.py", hello])
                for names in ([case, hello], [case.replace("hello", "input")]):
                    with self.assertRaises(ValueError):
                        command(names)
                volume.rmdir()
                volume.symlink_to(root)
                with self.assertRaises(ValueError):
                    command([case])

    def test_refuse_arbitrary_commands(self):
        for name in ("../outside", "--watch", "org.wikipedia", "m06-unknown-1234567890"):
            with self.assertRaises(ValueError):
                command([name])

    def test_m06(self):
        self.assertEqual(command(["v6-layout"]), ["m06_suite.py", "--only", "v6-layout"])
        for bad in (["v6-../x"], ["v6-layout", "--list"], ["v6-missing"]):
            with self.assertRaises(ValueError):
                command(bad)
        from m06_suite import plan, select
        from batch import identifiers
        cases = list(plan())
        names = identifiers(select(cases, ["v6-layout"]))
        self.assertIn("v6-build", names)
        self.assertIn("v6-pixels-layout", names)
        self.assertIn("v6-metrics-layout", names)
        self.assertNotIn("v6-hello", names)
        self.assertNotIn("M00", identifiers(cases))

    def test_counter_selection_excludes_unrelated_sessions(self):
        self.assertEqual(command(["v6-counter"]), ["m06_suite.py", "--only", "v6-counter"])
        from m06_suite import plan, select, flatten
        names = {case.name for cohort in select(list(plan()), ["v6-counter"]) for case in flatten(cohort)}
        self.assertTrue({"v6-counter", "v6-store-counter", "v6-pixels-counter", "v6-metrics-counter"} <= names)
        self.assertFalse({"v6-layout", "v6-input", "v6-hello", "v6-same", "v6-distinct"} & names)

    def test_fast_resize_skips_android(self):
        from m06_suite import plan, select, flatten
        cases = [c.name for group in select(list(plan()), ["v6-resize"]) for c in flatten(group)]
        self.assertEqual(cases, ["v6-metal-build", "v6-resize"])

    def test_local(self):
        self.assertEqual(command(["panel"]), ["m05_suite.py", "local", "--only", "panel"])

    def test_prerequisites(self):
        command(["sandbox"])
        from m05_suite import matrix
        from source_watch import affected
        plan, retained = affected(matrix({"sandbox"}, "test"), {"sandbox"}, lambda _: False)
        self.assertFalse(retained)
        self.assertEqual([case.name for group in plan for case in group], ["apk", "worker", "sandbox"])


if __name__ == "__main__":
    unittest.main()
