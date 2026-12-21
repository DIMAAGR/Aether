import struct
import unittest

from parcel_read_reference import PACKAGE, PREFIX, SEARCH, UI, string16, validate


def pair(descriptor, tail, value):
    return (struct.pack("<IiI", 0x80000000, -1, 0x53595354) + string16(descriptor) + tail).hex() + "," + struct.pack("<iI", 0, value).hex()


def report():
    own = struct.pack("<i", 1) + string16(PACKAGE) + string16(PACKAGE + ".ParcelReadProbe$PlainActivity")
    return (f"{PREFIX}package={PACKAGE}|pid=31|uid=10021|mode=1|night=1|contrast=0"
            f"|ui5={pair(UI, b'', 1)}|ui7={pair(UI, b'', 1)}|ui27={pair(UI, b'', 0)}"
            f"|searchOwn={pair(SEARCH, own, 0)}|searchNull={pair(SEARCH, bytes(4), 0)}\n"
            "INSTRUMENTATION_CODE: -1\n")


class ParcelReadTest(unittest.TestCase):
    def test_valid(self):
        validate(report())

    def test_rejects_wrong_value_or_parcel(self):
        valid = report()
        for bad in (valid.replace("pid=31", "pid=0"),
                    valid.replace("mode=1", "mode=2"),
                    valid.replace(pair(UI, b"", 1), pair(UI, b"", 2), 1),
                    valid.replace(pair(UI, b"", 1), pair(UI, bytes(4), 1), 1),
                    valid.replace(pair(SEARCH, bytes(4), 0), pair(SEARCH, b"", 0)),
                    valid.replace(pair(UI, b"", 1), pair(UI, b"", 1) + "00", 1),
                    valid.replace("INSTRUMENTATION_CODE: -1", "INSTRUMENTATION_CODE: 0"),
                    valid + valid, "FATAL EXCEPTION: main\n" + valid):
            with self.subTest(report=bad), self.assertRaises(ValueError):
                validate(bad)


if __name__ == "__main__":
    unittest.main()
