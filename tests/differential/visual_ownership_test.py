import unittest

from visual_ownership import generations, receipts, focus_delivery


class Ownership(unittest.TestCase):
    def test_focus_interruption_requires_android_cancel_and_withheld_move(self):
        from visual_cohort import check_drag_interruption, LayoutFocusInterrupted
        loss = "window focus lost\nlayout drag withheld without focus step=2"
        with self.assertRaises(LayoutFocusInterrupted):
            check_drag_interruption([0, 3, 0, 2, 3], loss)
        check_drag_interruption([0, 3, 0, 2, 3], "window focus lost")
        check_drag_interruption([0, 3, 0, 2, 1], loss)
        check_drag_interruption([0, 3, 2, 2, 3], loss)

    def test_focus_requires_separate_lookup_after_ack(self):
        listener = "surfaceflinger: accepted server input listener"
        boot = "surfaceflinger: bootFinished observed"
        watch = "surfaceflinger: linked window for acknowledged focus"
        ack = "surfaceflinger: acknowledged update=2 listener=1"
        acquire = "surfaceflinger: acquired inputflinger for acknowledged focus"
        send = "surfaceflinger: submitted focus to inputflinger"
        ready = [listener, ack, watch, acquire, send]
        for rows in (ready, [listener, boot, *ready[1:]], [*ready, boot]):
            self.assertEqual(focus_delivery("\n".join(rows)), 1)
        for rows in ([boot, ack, watch, acquire, send], [listener, watch, ack, acquire, send],
                     [listener, ack, acquire, send], [listener, ack, watch, send], ready[:-1],
                     [*ready, watch], [*ready, acquire, acquire, send],
                     ["surfaceflinger: bootFinished linked window", *ready]):
            with self.assertRaises(ValueError):
                focus_delivery("\n".join(rows))

    def test_receipts(self):
        trace = ("metal completed frame=1\npresented=1 time=1\n"
                 f"metal completed frame={(1 << 62)+1}\npanel receipt=1 alpha=1 time=2")
        self.assertEqual(receipts(trace), 2)
        for bad in (trace.replace("completed frame=1", "completed frame=3"),
                    trace.replace("receipt=1", "receipt=2"), trace.split("\n", 1)[1],
                    trace + "\nmetal completed frame=1", ""):
            with self.assertRaises(ValueError):
                receipts(bad)

    def test_foreign_or_stale_buffer(self):
        lines = [
            "surfaceflinger: canvas layer=8 frame=1 buffer=4294967298 extent=1200x2667",
            "surfaceflinger: accepted layer=8 generation=4 pid=1 frame=1 format=2 stride=1200 acquire=NO_FENCE",
            "surfaceflinger: queued layer=8 number=1 id=4294967298",
            "surfaceflinger: retired layer=8 generation=4 last=1 queued=0 died=false",
        ]
        def audit(stream, lost=False):
            return generations(stream, 1, 8, 1, lost)
        self.assertEqual(audit(lines)["allocations"], 1)
        self.assertEqual(audit(lines[:-1], True)["unobserved_retirements"], [8])
        for bad in (lines[:-1], lines + lines, lines[:2] + lines[3:] + lines[2:3]):
            with self.assertRaises(ValueError):
                audit(bad)
        for i, before, after in [(0, "4294967298", "8589934594"), (1, "pid=1", "pid=2"),
                                (1, "stride=1200", "stride=1199"), (1, "format=2", "format=1"),
                                (1, "NO_FENCE", "unverified"), (3, "last=1", "last=2"),
                                (3, "generation=4", "generation=5"), (3, "queued=0", "queued=1")]:
            mutated = lines.copy()
            mutated[i] = mutated[i].replace(before, after)
            with self.subTest(before=before), self.assertRaises(ValueError):
                audit(mutated)


if __name__ == "__main__":
    unittest.main()
