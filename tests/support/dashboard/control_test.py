"""Keep named requests inside the existing test plan and dependency closure."""
import unittest
from request import command


class Control(unittest.TestCase):
    def test_refuse_arbitrary_commands(self):
        for name in ("../outside", "--watch", "org.wikipedia", "m06-unknown-1234567890"):
            with self.assertRaises(ValueError):
                command([name])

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
