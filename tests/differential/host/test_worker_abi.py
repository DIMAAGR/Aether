"""Regression cases for the pre-link extent and the linked padding check."""
from contextlib import redirect_stderr
from hashlib import sha256
from io import StringIO
import unittest

from worker_abi import Instruction, bounds, check_reference, verify_frame


NAME = "_frame"
CALLEE = "_callee"
CALL = ("bl", CALLEE, bytes.fromhex("00000094"))
RET = ("ret", "", bytes.fromhex("c0035fd6"))
NOP = ("nop", "", bytes.fromhex("1f2003d5"))
ZERO = ("udf", "#0x0", bytes(4))
EXPECTED = "\t".join((NAME, "2", sha256(b"bl _callee\nret").hexdigest(), CALLEE))


def instructions(words, base):
    return [Instruction(base + 4 * i, raw, op, args)
            for i, (op, args, raw) in enumerate(words)]


def verify(obj, binary):
    report = verify_frame(NAME, instructions(obj, 32), instructions(binary, 128), [CALLEE])
    check_reference(report, EXPECTED)


class FrameTests(unittest.TestCase):
    def test_no_padding(self):
        verify([CALL, RET], [("bl", CALLEE, bytes.fromhex("0a000094")), RET])

    def test_zero_fill_between_frames_is_reported(self):
        with redirect_stderr(StringIO()) as diagnostics:
            verify([CALL, RET], [CALL, RET] + [ZERO] * 15)
        self.assertIn("0x88..0xc4\t60 zero bytes", diagnostics.getvalue())

    def test_modified_instruction(self):
        with self.assertRaisesRegex(ValueError, "instructions"):
            verify([CALL, RET], [CALL, NOP])
        with self.assertRaisesRegex(ValueError, "reference"):
            verify([CALL, NOP], [CALL, NOP])

    def test_extra_instruction_inside_frame_including_after_return(self):
        for extra in [NOP, ZERO]:
            with self.subTest(extra=extra), self.assertRaisesRegex(ValueError, "reference"):
                verify([CALL, RET, extra], [CALL, RET, extra])

    def test_changed_direct_target(self):
        other = ("bl", "_other", CALL[2])
        with self.assertRaisesRegex(ValueError, "direct calls"):
            verify([other, RET], [other, RET])
        with self.assertRaisesRegex(ValueError, "branch targets"):
            verify([CALL, RET], [other, RET])

    def test_unexpected_code_in_gap(self):
        with self.assertRaisesRegex(ValueError, "outside frame at 0x8c"):
            verify([CALL, RET], [CALL, RET, ZERO, NOP])

    def test_missing_duplicate_and_inconsistent_bounds(self):
        section = range(0, 32)
        for starts in [[], [(0, NAME), (4, NAME)], [(2, NAME)], [(32, NAME)],
                       [(4, NAME), (11, "_next")]]:
            with self.subTest(starts=starts), self.assertRaises(ValueError):
                bounds(NAME, starts, section)
        self.assertEqual(bounds(NAME, [(4, NAME), (16, "_next")], section), range(4, 16, 4))
        with self.assertRaisesRegex(ValueError, "bounds"):
            verify([CALL, RET], [CALL])


if __name__ == "__main__":
    unittest.main()
