"""A codec discovery wait can delay storage independently of the APK."""
import unittest

from storage_overlap import overlap


SERVER = """12-15 17:06:44.331 72230    79 I ServiceManagerCppClient: Waiting for service 'media.player'
12-15 17:06:49.260 72230    10 I ActivityManager: User 0 state changed from RUNNING_LOCKED to RUNNING_UNLOCKING
12-15 17:06:49.401 72230    79 W ServiceManagerCppClient: Service media.player didn't start. Returning NULL
12-15 17:06:49.409 72230    79 I StorageManagerService: Resetting vold...
12-15 17:06:49.412 72230    79 W StorageManagerService: UNLOCK_USER lost from vold reset, will retry, user:0
"""


class StorageOverlap(unittest.TestCase):
    def test_separate_intervals_and_rejection(self):
        result = overlap(SERVER, "binder: TF_CLEAR_BUF method 8\nvold: rejected code=8 exception=-7\n")
        self.assertEqual(result["media_wait_ms"], 5070)
        self.assertEqual(result["fallback_to_reset_ms"], 8)
        self.assertEqual(result["reset_minus_unlocking_ms"], 149)
        self.assertEqual(result["user_started_errors"], "-7")
        self.assertEqual(result["retry"], 1)

    def test_local_requires_discovery_on_reset_thread_without_remote_wait(self):
        local = "\n".join(SERVER.splitlines()[1:]).replace(
            "ServiceManagerCppClient: Service media.player didn't start. Returning NULL",
            "MediaCodecList: Allowing only non-surface-encoder OMX codecs")
        result = overlap(local, "", local=True)
        self.assertEqual(result["media_wait_ms"], 0)
        self.assertIsNone(result["fallback_to_reset_ms"])
        for invalid in (SERVER, local.replace("79 W", "80 W"), local.replace("OMX", "other")):
            with self.assertRaises(ValueError):
                overlap(invalid, "", local=True)

    def test_ambiguous_or_unrelated_intervals(self):
        for text in (SERVER + SERVER, SERVER.replace("79 W", "80 W"), SERVER.replace("49.401", "49.501")):
            with self.assertRaises(ValueError):
                overlap(text, "")


if __name__ == "__main__":
    unittest.main()
