import unittest

from capture_click import keyboard_replies


def records():
    for index, code in enumerate((24, 3, 2)):
        yield (f"binder-capture id={index} dir=request sender=dev.aether.probes.counter "
               f"target=system_server interface=android.hardware.input.IInputManager code={code} "
               "objects=- hex=00")
        yield f"binder-capture id={index} dir=reply status=0 objects=- hex=00000000"


class InputReference(unittest.TestCase):
    def test_reply_is_bound_to_the_request(self):
        lines = list(records())
        result = keyboard_replies(lines[::2] + lines[::-2])
        self.assertEqual(set(result), {2, 3, 24})

    def test_reject_incomplete_or_failed_response(self):
        lines = list(records())
        for before, after in [("status=0", "status=1"), ("hex=00000000", "hex=01000000"),
                              ("objects=-", "objects=0"), ("id=2", "id=9")]:
            with self.assertRaises(ValueError):
                keyboard_replies(lines[:-1] + [lines[-1].replace(before, after)])
        with self.assertRaises(ValueError):
            keyboard_replies(lines[:-1])

    def test_never_substitute_another_caller_or_owner(self):
        for original in ["dev.aether.probes.counter", "system_server", "IInputManager"]:
            with self.assertRaises(ValueError):
                keyboard_replies(line.replace(original, "other") for line in records())


if __name__ == "__main__":
    unittest.main()
