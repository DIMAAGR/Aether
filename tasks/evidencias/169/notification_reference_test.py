import unittest

from notification_reference import PACKAGE, PREFIX, validate


def report():
    return (PREFIX + f"package={PACKAGE}|pid=7|uid=10009|contextUid=10009|target=35|permission=-1"
            "|enabled=false|importance=0|channel=absent|channels=0|repeated=true\n"
            "INSTRUMENTATION_CODE: -1\n")


class NotificationReferenceTest(unittest.TestCase):
    def test_fresh_package_and_negative_results(self):
        valid = report()
        self.assertEqual(validate(valid)["channels"], "0")
        for wrong in (valid.replace("permission=-1", "permission=0"), valid.replace("enabled=false", "enabled=true"),
                      valid.replace("uid=10009", "uid=0"), valid.replace("contextUid=10009", "contextUid=10010"),
                      valid.replace("importance=0", "importance=3"), valid.replace("channel=absent", "channel=present"),
                      valid.replace("channels=0", "channels=1"), valid.replace("repeated=true", "repeated=false"),
                      valid.replace("CODE: -1", "CODE: 0"), valid + valid, valid + 'Exception in thread "test"\n',
                      "\n".join(reversed(valid.splitlines()))):
            with self.assertRaises(ValueError):
                validate(wrong)


if __name__ == "__main__":
    unittest.main()
