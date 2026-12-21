"""Contract of the standalone scheduling reference, without a guest."""
import unittest

from priority_reference import validate


class Samples(unittest.TestCase):
    valid = """INSTRUMENTATION_RESULT: creator=10012,10,0,5,0::/top-app
INSTRUMENTATION_RESULT: before=10012,11,0,5,0::/top-app
INSTRUMENTATION_RESULT: foreground=10012,11,-2,5,0::/top-app
INSTRUMENTATION_RESULT: restored=10012,11,0,5,0::/top-app
INSTRUMENTATION_RESULT: after=10012,10,0,5,0::/top-app
INSTRUMENTATION_RESULT: child=10012,12,0,5,0::/top-app
INSTRUMENTATION_RESULT: managed=10012,11,-2,6,0::/top-app
INSTRUMENTATION_RESULT: managedChild=10012,13,-2,6,0::/top-app
INSTRUMENTATION_RESULT: managedRestored=10012,11,0,5,0::/top-app
INSTRUMENTATION_RESULT: nativeForeground=10012,14,-2,0
INSTRUMENTATION_RESULT: nativeManaged=10012,15,-2,0
INSTRUMENTATION_RESULT: nativeRestored=10012,16,0,0
INSTRUMENTATION_CODE: -1
"""

    def test_java_inheritance_and_native_request_are_distinct(self):
        validate(self.valid)
        for sample in (self.valid.replace(",12,0", ",12,-2"),
                       self.valid.replace(",13,-2,6", ",13,0,5")):
            with self.assertRaises(ValueError):
                validate(sample)

    def test_native_children(self):
        for bad in ["10012,14,0,0", "10012,11,-2,0", "10011,14,-2,0", "10012,14,-2,1"]:
            with self.assertRaises(ValueError):
                validate(self.valid.replace("10012,14,-2,0", bad))
        with self.assertRaises(ValueError):
            validate(self.valid.replace("nativeRestored", "nativeMissing"))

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
                       self.valid.replace("11,-2,6", "11,-2,5"),
                       self.valid.replace("after=10012,10,0", "after=10012,10,-2"),
                       self.valid.replace("restored=10012,11,0", "restored=10012,11,-2")):
            with self.assertRaises(ValueError):
                validate(sample)


if __name__ == "__main__":
    unittest.main()
