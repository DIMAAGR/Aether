import contextlib
import io
import os
from pathlib import Path
import unittest

from session_inputs import compare, input_path


class SessionInputsTest(unittest.TestCase):
    def test_normalized_test_inputs_only(self):
        root = Path("/owned/checkout")
        self.assertEqual(input_path("/owned/checkout/tests/a/../b", os.O_RDONLY, root), "tests/b")
        self.assertEqual(input_path(b"/owned/checkout/tests/b", os.O_RDONLY, root), "tests/b")
        self.assertIsNone(input_path("/owned/checkout/tests/../src/a", os.O_RDONLY, root))
        self.assertIsNone(input_path("/owned/checkout/tests-owned/a", os.O_RDONLY, root))
        self.assertIsNone(input_path(7, os.O_RDONLY, root))
        for flags in (os.O_WRONLY, os.O_RDWR, os.O_CREAT, os.O_TRUNC, os.O_APPEND):
            with self.assertRaises(ValueError):
                input_path("/owned/checkout/tests/a", flags, root)

    def test_lock_rejects_new_and_retired_inputs(self):
        with contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(compare({"tests/a"}, {"tests/a"}), 0)
            self.assertEqual(compare({"tests/a", "tests/b"}, {"tests/a"}), 1)
            self.assertEqual(compare(set(), {"tests/a"}), 1)


if __name__ == "__main__":
    unittest.main()
