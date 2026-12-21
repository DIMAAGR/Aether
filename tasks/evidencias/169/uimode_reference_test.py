"""Offline controls for the SDK UI-mode observation report."""
import unittest

from uimode_reference import FIELDS, PACKAGE, PREFIX, validate


def sample(**changes):
    values = dict(package=PACKAGE, pid="41", uid="10022", contextUid="10022",
                  unlocked="true", sameManager="true", configuration="17", mode="1",
                  night="1", contrastBits="0", firstCallbacks="0", secondCallbacks="0",
                  finalConfiguration="17", finalMode="1", finalNight="1",
                  finalContrastBits="0", finalPid="41", finalUid="10022")
    values.update(changes)
    return PREFIX + "|".join(f"{key}={values[key]}" for key in FIELDS) + "\nINSTRUMENTATION_CODE: -1\n"


class UiModeReport(unittest.TestCase):
    def test_static_light_and_dark_profiles(self):
        self.assertEqual(validate(sample())["configuration"], 17)
        reference = sample(configuration="33", finalConfiguration="33", night="2", finalNight="2",
                           contrastBits="3204448256", finalContrastBits="3204448256")
        self.assertEqual(validate(reference)["configuration"], 33)

    def test_changed_or_inconsistent_policy(self):
        for changes in (dict(finalMode="2"), dict(mode="4", finalMode="4"),
                        dict(night="2", finalNight="2"), dict(firstCallbacks="1"),
                        dict(secondCallbacks="1"), dict(finalContrastBits="1"),
                        dict(contrastBits="2143289344", finalContrastBits="2143289344"),
                        dict(contrastBits="1073741824", finalContrastBits="1073741824")):
            with self.subTest(changes=changes), self.assertRaises(ValueError):
                validate(sample(**changes))

    def test_identity_and_completion(self):
        report = sample()
        for bad in (sample(finalPid="42"), sample(contextUid="10023"), sample(unlocked="false"),
                    sample(sameManager="false"), report.replace("|mode=1", ""), report + report,
                    report.replace("CODE: -1", "CODE: 0"), report + "FATAL EXCEPTION: main\n"):
            with self.assertRaises(ValueError):
                validate(bad)


if __name__ == "__main__":
    unittest.main()
