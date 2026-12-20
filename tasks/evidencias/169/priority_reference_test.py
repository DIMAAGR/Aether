"""Contract of the standalone scheduling reference, without a guest."""
import unittest

from priority_reference import validate


class Samples(unittest.TestCase):
    valid = """INSTRUMENTATION_RESULT: creator=10012,10,0,0::/top-app
INSTRUMENTATION_RESULT: before=10012,11,0,0::/top-app
INSTRUMENTATION_RESULT: foreground=10012,11,-2,0::/top-app
INSTRUMENTATION_RESULT: restored=10012,11,0,0::/top-app
INSTRUMENTATION_RESULT: after=10012,10,0,0::/top-app
INSTRUMENTATION_RESULT: child=10012,12,-2,0::/top-app
INSTRUMENTATION_CODE: -1
"""

    def test_child_inheritance_is_an_observation(self):
        validate(self.valid)
        validate(self.valid.replace(",12,-2", ",12,0"))

    def test_incomplete_or_different_process(self):
        for sample in (self.valid.split("INSTRUMENTATION_CODE")[0],
                       self.valid.replace("10012", "2000"),
                       self.valid.replace("10012,12", "10013,12"),
                       self.valid.replace("10012,12", "10012,11"),
                       self.valid + self.valid.splitlines()[2]):
            with self.assertRaises(ValueError):
                validate(sample)

    def test_foreground_and_both_restorations(self):
        for sample in (self.valid.replace(",11,-2", ",11,0"),
                       self.valid.replace("after=10012,10,0", "after=10012,10,-2"),
                       self.valid.replace("restored=10012,11,0", "restored=10012,11,-2")):
            with self.assertRaises(ValueError):
                validate(sample)


if __name__ == "__main__":
    unittest.main()
