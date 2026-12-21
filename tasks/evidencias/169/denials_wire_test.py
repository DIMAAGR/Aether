import struct
import unittest

from denials_wire import APPOPS, GET_USAGE_STATS, MODE_DEFAULT, OPERATIONS, OWN_UID, PACKAGE, exception_reply, string16, verify


def example():
    tails = (
        string16("network") + struct.pack("<4i", 1, 0, 0, 0) + string16(PACKAGE) + struct.pack("<i", -1),
        string16("aether.own.missing") + bytes(8) + string16(PACKAGE) + struct.pack("<i", -1),
        struct.pack("<iqq", 0, 100000, 160000) + string16(PACKAGE) + bytes(4),
    )
    denied = struct.pack("<i", -1) + string16("Permission denied") + bytes(4)
    lines = []
    for index, (interface, code) in enumerate(OPERATIONS * 2, 1):
        tail = tails[(index - 1) % 3]
        data = bytes(8) + b"TSYS" + string16(interface) + tail
        result = bytes(8) if index % 3 == 0 else denied
        lines.extend((f"binder-capture id={index} dir=request sender={PACKAGE} target=system_server "
                      f"interface={interface} code={code} objects=- hex={data.hex()}",
                      f"binder-capture id={index} dir=reply status=0 objects=- hex={result.hex()}"))
    return lines


class DenialsWireTest(unittest.TestCase):
    def test_complete_rounds(self):
        self.assertEqual(verify("\n".join(example())), 6)

    def test_reject_incomplete_or_wrong_capture(self):
        lines = example()
        for candidate in (
            lines[:-1], lines + lines[:2], lines[2:], lines[:2] + lines[4:6] + lines[2:4] + lines[6:],
            [lines[0].replace("target=system_server", "target=other"), *lines[1:]],
            [lines[0].replace("objects=-", "objects=4"), *lines[1:]],
            [lines[0] + " id=1", *lines[1:]],
            [lines[0] + " malformed", *lines[1:]],
            [lines[0].replace("id=1", "id=01"), *lines[1:]],
            [lines[0][:-2] + "00", *lines[1:]],
            [lines[0], lines[1].replace("status=0", "status=1"), *lines[2:]],
            [*lines[:5], lines[5][:-2] + "01", *lines[6:]],
            [*lines, "Exception in thread \"main\" fake"],
        ):
            with self.subTest(candidate=candidate[-1]), self.assertRaises(ValueError):
                verify("\n".join(candidate))

    def test_own_appops_default(self):
        interface, code = APPOPS
        tail = struct.pack("<ii", GET_USAGE_STATS, OWN_UID) + string16(PACKAGE)
        data = bytes(8) + b"TSYS" + string16(interface) + tail
        request = (f"binder-capture id=7 dir=request sender={PACKAGE} target=system_server "
                   f"interface={interface} code={code} objects=- hex={data.hex()}")
        reply = f"binder-capture id=7 dir=reply status=0 objects=- hex={struct.pack('<ii', 0, MODE_DEFAULT).hex()}"
        lines = [request, reply, *example(), request.replace("id=7", "id=8"), reply.replace("id=7", "id=8")]
        self.assertEqual(verify("\n".join(lines), appops=True), 8)
        for wrong in (
            [*lines[:1], reply[:-8] + "00000000", *lines[2:]],
            [lines[0].replace(tail.hex(), (struct.pack("<ii", GET_USAGE_STATS, OWN_UID+1)+string16(PACKAGE)).hex()), *lines[1:]],
            [lines[0].replace(tail.hex(), (struct.pack("<ii", GET_USAGE_STATS+1, OWN_UID)+string16(PACKAGE)).hex()), *lines[1:]],
            lines[2:], lines[:-2], [*lines[2:4], *lines[:2], *lines[4:]],
        ):
            with self.assertRaises(ValueError):
                verify("\n".join(wrong), appops=True)

    def test_exception_framing(self):
        message = struct.pack("<i", -1) + string16("Permission denied")
        stack = string16("stack")
        exception_reply(message + struct.pack("<i", 4 + len(stack)) + stack)
        for data in (bytes(12), message, message + bytes(8),
                     message + struct.pack("<i", 12) + stack):
            with self.subTest(data=data), self.assertRaises(ValueError):
                exception_reply(data)


if __name__ == "__main__":
    unittest.main()
