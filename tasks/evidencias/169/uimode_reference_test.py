"""Offline controls for the SDK UI-mode observation report."""
import unittest
import struct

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

    def test_exact_listener_cycle(self):
        report = sample(secondCallbacks="1", finalContrastBits="1056964608").replace(
            "|finalUid=10022\n", "|finalUid=10022|targetBits=1056964608|callbackBits=1056964608\n")
        ready = "INSTRUMENTATION_STATUS: contrastStage=ready\n"
        changed = "INSTRUMENTATION_STATUS: contrastStage=changed\n"
        report = ready + changed + report
        self.assertEqual(validate(report, cycle=True)["secondCallbacks"], 1)
        for bad in (report.replace("firstCallbacks=0", "firstCallbacks=1"),
                    report.replace("secondCallbacks=1", "secondCallbacks=2"),
                    report.replace("callbackBits=1056964608", "callbackBits=0"),
                    report.replace("finalContrastBits=1056964608", "finalContrastBits=0"),
                    report.replace(ready, ""), report.replace(changed, changed + changed)):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                validate(bad, cycle=True)

    def test_wire_callback_and_object_span(self):
        def header(descriptor):
            raw = bytes.fromhex("00000080ffffffff54535953") + struct.pack("<I", len(descriptor)) + descriptor.encode("utf-16-le") + b"\0\0"
            return raw + bytes((-len(raw)) % 4)
        request = header("android.app.IUiModeManager")
        callback = header("android.app.IUiModeManagerCallback") + struct.pack("<I", 1056964608)
        report = sample(secondCallbacks="1", finalContrastBits="1056964608").replace(
            "|finalUid=10022\n", f"|finalUid=10022|targetBits=1056964608|callbackBits=1056964608"
            f"|objectOffset={len(request)}|requestSize={len(request)+28}|headerHex={request.hex()}|replyHex=00000000"
            f"|rawCalls=1|rawCode=1|rawFlags=17|callerUid=1000|rawBits=1056964608|callbackHex={callback.hex()}\n")
        report = "INSTRUMENTATION_STATUS: contrastStage=ready\nINSTRUMENTATION_STATUS: contrastStage=changed\n" + report
        self.assertEqual(validate(report, cycle=True, wire=True)["objectOffset"], len(request))
        for old, new in (("rawCalls=1", "rawCalls=2"), ("callerUid=1000", "callerUid=10009"),
                         ("rawFlags=17", "rawFlags=1"), ("rawFlags=17", "rawFlags=16"), ("rawCode=1", "rawCode=2"),
                         (f"requestSize={len(request)+28}", f"requestSize={len(request)+24}"),
                         ("replyHex=00000000", "replyHex=01000000"), (callback.hex(), callback.hex() + "00"),
                         (request.hex(), header("android.app.ISearchManager").hex()),
                         (callback.hex(), (callback[:-4] + b"\0\0\0\0").hex())):
            with self.subTest(old=old), self.assertRaises(ValueError):
                validate(report.replace(old, new), cycle=True, wire=True)


if __name__ == "__main__":
    unittest.main()
