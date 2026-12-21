import unittest

from appsearch_reference import PACKAGE, PHASES, PREFIX, validate, validate_reopen


def report(phase, pid=21, uid=10020):
    return (f"{PREFIX}phase={phase}|package={PACKAGE}|pid={pid}|uid={uid}|schema=1"
            f"|documents={0 if phase == 'empty' else 2}|hits={0 if phase == 'empty' else 1}"
            f"|missing=2|usage={1 if phase == 'write' else 0}|removed={2 if phase == 'reopen' else 0}\n"
            "INSTRUMENTATION_CODE: -1\n")


class AppSearchReferenceTest(unittest.TestCase):
    def test_three_processes(self):
        values = [validate(report(phase, 21 + i), phase) for i, phase in enumerate(PHASES)]
        validate_reopen(values)
        for invalid in (values[:2], [values[0], values[0], values[2]],
                        [values[0], values[1], dict(values[2], uid=10021)]):
            with self.assertRaises(ValueError):
                validate_reopen(invalid)

    def test_reject_incomplete_or_failed(self):
        valid = report("write")
        for bad in (valid.replace("pid=21", "pid=0"),
                    valid.replace("documents=2", "documents=0"),
                    valid.replace("hits=1", "hits=2"),
                    valid.replace("INSTRUMENTATION_CODE: -1", "INSTRUMENTATION_CODE: 0"),
                    valid + valid, "FATAL EXCEPTION: main\n" + valid,
                    valid.replace("phase=write", "phase=reopen")):
            with self.subTest(report=bad), self.assertRaises(ValueError):
                validate(bad, "write")


if __name__ == "__main__":
    unittest.main()
