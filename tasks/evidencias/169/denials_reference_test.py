import unittest
from denials_reference import PACKAGE, validate

VALID = (f"INSTRUMENTATION_RESULT: denials=package={PACKAGE}|pid=14|uid=10200|contextUid=10200"
         "|target=35|permissions=denied|before=3|after=3|location=denied|dropbox=denied|usage=empty|repeat=true\n"
         "INSTRUMENTATION_CODE: -1\n")


class DenialsTest(unittest.TestCase):
    def test_denied_own_identity_and_three_queries(self):
        self.assertEqual(validate(VALID)["usage"], "empty")
        self.assertEqual(validate(VALID.replace("before=3|after=3", "before=1|after=1"))["before"], "1")
        for wrong in (VALID.replace(PACKAGE, "other"), VALID.replace("pid=14", "pid=0"),
                      VALID.replace("uid=10200", "uid=1000"), VALID.replace("contextUid=10200", "contextUid=10201"),
                      VALID.replace("permissions=denied", "permissions=granted"), VALID.replace("target=35", "target=34"),
                      VALID.replace("before=3", "before=0"), VALID.replace("after=3", "after=1"),
                      VALID.replace("location=denied", "location=returned"), VALID.replace("dropbox=denied", "dropbox=returned"),
                      VALID.replace("usage=empty", "usage=nonempty"), VALID.replace("repeat=true", "repeat=false"),
                      VALID.replace("CODE: -1", "CODE: 0"), VALID + VALID, VALID.splitlines()[0],
                      VALID + 'Exception in thread "fixture"\n'):
            with self.assertRaises(ValueError):
                validate(wrong)


if __name__ == "__main__":
    unittest.main()
