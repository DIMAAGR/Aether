import unittest

from textclassification_reference import PACKAGE, PREFIX, validate


def report(default="false"):
    return (PREFIX + f"package={PACKAGE}|pid=7|uid=10009|contextUid=10009|defaultNoOp={default}"
            "|override=true|selection=true|classification=true|links=true|destroy=true|refused=true|survivor=true|restored=true\n"
            "INSTRUMENTATION_CODE: -1\n")


class TextClassificationReferenceTest(unittest.TestCase):
    def test_default_variants_and_negative_lifetimes(self):
        self.assertEqual(validate(report()), "false")
        self.assertEqual(validate(report("true")), "true")
        valid = report()
        for wrong in (valid.replace("refused=true", "refused=false"), valid.replace("uid=10009", "uid=0"),
                      valid.replace("contextUid=10009", "contextUid=10010"), valid.replace("survivor=true", "survivor=false"),
                      valid.replace("-1", "0"), valid + valid, valid + 'Exception in thread "test"\n',
                      "\n".join(reversed(valid.splitlines()))):
            with self.assertRaises(ValueError):
                validate(wrong)


if __name__ == "__main__":
    unittest.main()
