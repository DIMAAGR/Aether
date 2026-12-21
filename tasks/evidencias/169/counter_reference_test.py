"""Offline directed-collection receipt controls; no app execution."""
import unittest

from counter_reference import TARGET, schedule, verify_receipts
import counter_clicks_test


class DirectedReceipts(unittest.TestCase):
    def setUp(self):
        self.fixture = counter_clicks_test.Receipts()
        self.fixture.setUp()
        self.addCleanup(self.fixture.doCleanups)
        self.session = self.fixture.log
        self.delays = [0] * TARGET
        self.clock = (f"clock mach_ns=100 monotonic_ns=350 spread_ns=40 target={TARGET} "
                      "gap_low_ms=0 gap_high_ms=400\nclock_end mach_ns=50000 monotonic_ns=50250 spread_ns=40")
        self.build()

    def build(self, delays=None):
        if delays is None:
            delays = self.delays
        row = "counter delays_ms=" + ",".join(map(str, delays))
        self.fixture.build(TARGET, row + "\n" + self.clock)

    def test_fixed_schedule_and_complete_receipts(self):
        self.assertEqual(schedule(), schedule())
        self.assertEqual(len(schedule()), TARGET)
        self.assertTrue(all(0 <= value <= 400 for value in schedule()))
        result = verify_receipts(self.session, self.delays)
        self.assertEqual((len(result["clicks"]), len(result["counts"])), (TARGET, TARGET + 1))

    def test_reject_missing_mismatched_and_early_schedule(self):
        self.fixture.build(TARGET, self.clock)
        with self.assertRaisesRegex(ValueError, "delay schedule"):
            verify_receipts(self.session, self.delays)
        early = [1, *self.delays[1:]]
        self.build(early)
        with self.assertRaisesRegex(ValueError, "delay schedule"):
            verify_receipts(self.session, self.delays)
        with self.assertRaisesRegex(ValueError, "scheduled delay"):
            verify_receipts(self.session, early)

    def test_reject_missing_revoke_and_altered_strip(self):
        trace = self.session / "preview.stdout"
        trace.write_text(trace.read_text().removesuffix("revoked\n"))
        with self.assertRaisesRegex(ValueError, "revocation"):
            verify_receipts(self.session, self.delays)
        self.build()
        (self.session / "clicks/count-1.png").write_bytes(b"altered")
        with self.assertRaisesRegex(ValueError, "altered"):
            verify_receipts(self.session, self.delays)


if __name__ == "__main__":
    unittest.main()
