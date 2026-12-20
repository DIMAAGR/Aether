import contextlib
import io
from pathlib import Path
import tempfile
import unittest

import binder_count


CALL = "binder-count sender=app target=system_server interface=android.media.IAudioService code=51 oneway=1 n=4\n"
MISS = "binder-absent sender=app name=power n=1\n"
END = "binder-count-end keys=1 absent=1\n"


class Counts(unittest.TestCase):
    def setUp(self):
        root = tempfile.TemporaryDirectory()
        self.addCleanup(root.cleanup)
        self.folder = Path(root.name)
        self.log = self.folder / "authority.stderr"

    def test_single_report_among_diagnostics(self):
        self.log.write_text("other\n" + CALL + MISS + END + "finished\n")
        calls, missing = binder_count.read(self.folder)
        self.assertEqual(calls[("app", "system_server", "android.media.IAudioService", "51", "1")], 4)
        self.assertEqual(missing[("app", "power")], 1)

    def test_fail_closed(self):
        for data in (CALL + MISS, CALL + MISS + END.rstrip(), CALL + MISS + END * 2,
                     CALL * 2 + MISS + END, CALL + MISS * 2 + END, CALL + END + MISS,
                     CALL + MISS + END + CALL, CALL + "binder-absent broken\n" + MISS + END,
                     CALL.replace("n=4", "n=0") + MISS + END,
                     CALL + MISS + "binder-count incomplete: write\n" + END):
            with self.subTest(data=data), self.assertRaises(ValueError):
                self.log.write_text(data)
                binder_count.read(self.folder)

    def test_no_partial_average(self):
        self.log.write_text(CALL + MISS + END)
        out = io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(binder_count.main([self.folder, self.folder / "missing"]), 1)
        self.assertEqual(out.getvalue(), "")
