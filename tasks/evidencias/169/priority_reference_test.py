"""Contract of the standalone scheduling reference, without a guest."""
import unittest

from priority_reference import JAVA, LOWERED, validate


def lowered():
    """Own-thread changes: request, Bionic child, restoration."""
    thread, group = "10012,11", "0::/top-app"
    samples = [(f"lowered{n}", f"{thread},{n},5,{group}") for n in LOWERED]
    samples += [(f"nativeLowered{n}", f"10012,{20 + n},{n},0") for n in LOWERED]
    samples += [(f"loweredRestored{n}", f"{thread},0,5,{group}") for n in LOWERED]
    samples += [(f"java{level}", f"{thread},{n},{level},{group}") for level, n in JAVA.items()]
    samples += [("raised", f"{thread},-2,5,{group}")]
    samples += [(key, f"{thread},0,5,{group}") for key in ("raisedRestored", "javaRestored")]
    return "".join(f"INSTRUMENTATION_RESULT: {key}={value}\n" for key, value in samples)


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
""" + lowered()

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

    def test_lowered_own_thread(self):
        for before, after in [("lowered10=10012,11,10", "lowered10=10012,11,0"),
                              ("lowered10=10012,11,10,5,0::/top-app", "lowered10=10012,11,10,5,0::/background"),
                              ("loweredRestored19=10012,11,0", "loweredRestored19=10012,11,19"),
                              ("nativeLowered9=10012,29,9", "nativeLowered9=10012,29,0"),
                              ("raised=10012,11,-2", "raised=10012,11,10"),
                              ("java1=10012,11,19", "java1=10012,11,10"),
                              ("lowered16=", "lowered17=")]:
            self.assertIn(before, self.valid)
            with self.assertRaises(ValueError):
                validate(self.valid.replace(before, after))

    def test_foreground_and_both_restorations(self):
        for sample in (self.valid.replace(",11,-2", ",11,0"),
                       self.valid.replace("11,-2,6", "11,-2,5"),
                       self.valid.replace("after=10012,10,0", "after=10012,10,-2"),
                       self.valid.replace("restored=10012,11,0", "restored=10012,11,-2")):
            with self.assertRaises(ValueError):
                validate(sample)


if __name__ == "__main__":
    unittest.main()
