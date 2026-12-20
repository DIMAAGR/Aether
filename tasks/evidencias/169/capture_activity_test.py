"""Offline checks for the post-draw Activity reference collector."""
import unittest

from capture_activity import launches


def pair(index):
    return (
        f"binder-capture id={index} dir=request sender=org.fossify.math target=system_server "
        f"interface=android.app.IActivityTaskManager code=1 objects=84,348 hex={index:02x}" + "00" * 371,
        f"binder-capture id={index} dir=reply status=0 objects=- hex=0000000000000000",
    )


class ActivityReference(unittest.TestCase):
    def test_replies_may_interleave_but_requests_keep_order(self):
        first, first_reply = pair(1)
        second, second_reply = pair(2)
        self.assertEqual(launches([first, second, second_reply, first_reply]), [bytes([i]) + bytes(371) for i in (1, 2)])

    def test_rejects_replay_and_invalid_flat_binder_object_offsets(self):
        request, reply = pair(1)
        for duplicate in (request, reply):
            with self.assertRaises(ValueError):
                launches([request, reply, duplicate])
        for bad in ("-4,348", "84,88", "84,349", "84,352", "84", "348,84"):
            with self.assertRaises(ValueError):
                launches([request.replace("84,348", bad), reply])

    def test_foreign_messages_do_not_identify_the_target(self):
        request, reply = pair(1)
        for name in ("org.fossify.math", "system_server", "android.app.IActivityTaskManager"):
            self.assertEqual(launches([request.replace(name, "foreign"), reply]), [])

    def test_missing_failed_or_wrong_reply_is_not_reference_data(self):
        request, reply = pair(1)
        for invalid in ("", reply.replace("status=0", "status=1"), reply.replace("id=1", "id=2"),
                        reply.replace("objects=-", "objects=0"), reply.replace("hex=0", "hex=f")):
            with self.assertRaises(ValueError):
                launches([request, invalid])


if __name__ == "__main__":
    unittest.main()
