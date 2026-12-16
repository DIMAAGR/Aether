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
