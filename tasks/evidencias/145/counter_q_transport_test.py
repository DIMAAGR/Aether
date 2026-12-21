"""Directed negative controls on the retained own Counter Q transcript."""
import unittest

from counter_q_transport import SOURCE, correlate, recorded_session, schedule, suite_store, verify_receipts


class TransportTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        source = suite_store.ROOT / "suites/aet-169" / SOURCE / "counter-q"
        session = recorded_session(source)
        cls.text = (source / "stderr.log").read_text()
        cls.preview = (session / "preview.stdout").read_text()
        cls.frames = verify_receipts(session, schedule())["frames"]
        cls.pid = 59736
        cls.layer = 2

    def replay(self, text=None, preview=None):
        return correlate(self.text if text is None else text,
                         self.preview if preview is None else preview,
                         self.frames, self.pid, self.layer)

    def test_original_keeps_final_host_only_receipt(self):
        result = self.replay()
        self.assertEqual(len(result), 559)
        self.assertEqual(result[-2]["status"], "broker_confirmed")
        self.assertEqual(result[-1]["status"], "revoked_host_only")
        self.assertIsNone(result[-1]["broker_ack_ns"])
        self.assertEqual(sum(row["new_buffer_extent_bytes"] is not None for row in result), 3)

    def test_foreign_pid(self):
        with self.assertRaises(ValueError):
            self.replay(self.text.replace("pid=59736 frame=1", "pid=59737 frame=1", 1))

    def test_foreign_buffer(self):
        with self.assertRaises(ValueError):
            self.replay(self.text.replace("buffer=256564166393856", "buffer=1", 1))

    def test_duplicate_and_late_ack(self):
        marker = "surfaceflinger: timing receipt layer=2 frame=558 ns=113160986164000\n"
        self.assertIn(marker, self.text)
        for injected in (marker, marker.replace("frame=558", "frame=559")):
            with self.subTest(injected=injected), self.assertRaises(ValueError):
                self.replay(self.text.replace(marker, marker + injected, 1))

    def test_missing_revocation(self):
        with self.assertRaises(ValueError):
            self.replay(preview=self.preview.replace("revoked with frame=559 in flight", "revoked with frame=558 in flight"))


if __name__ == "__main__":
    unittest.main()
