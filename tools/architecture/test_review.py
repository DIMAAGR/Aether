"""One row per Rust body, including methods without repeated expressions."""
import io
import unittest

from tools.architecture import review


INVENTORY = """call-file\tx.rs\t60
call-function\tx.rs\t1:4\tcheck\t0\t0\t0\t0
call-repeat\tx.rs\t4:8\t2\t5:4,7:4\tf ()\teffect,wait
call-function\tx.rs\t4:8\tcheck\t3\t1\t2\t1
call-opaque\tx.rs\t4:8\t6:9\ttrace
call-edge\tx.rs\t4:8\t5:4\tf\tf ()\tblock
call-edge\tx.rs\t4:8\t6:4\tlock\tdata.lock ()\tloop,wait
call-edge\tx.rs\t4:8\t7:4\tf\tf ()\tbranch
"""


class Review(unittest.TestCase):
    def test_counts_loops_and_rejects_partial_receipts(self):
        bodies = review.inventory(io.StringIO(INVENTORY))
        self.assertEqual(len(bodies), 2)
        second = bodies["x.rs", "4:8"]
        self.assertEqual(second.counts(), (3, 1, 2, 1))
        self.assertEqual(second.loops, 1)
        self.assertEqual(second.waits, 1)
        self.assertEqual(second.name, "check")
        for broken in [INVENTORY.rsplit("call-edge", 1)[0],
                       INVENTORY + INVENTORY, INVENTORY.replace("2\t5:4", "3\t5:4"),
                       INVENTORY.replace("x.rs\t4:8\tcheck", "x.rs\t1:4\tcheck")]:
            with self.assertRaises(ValueError):
                review.inventory(io.StringIO(broken))

    def test_reviews_expire_on_change_and_cannot_cover_a_namesake(self):
        bodies = review.inventory(io.StringIO(INVENTORY), {"x.rs": 60})
        item = ("check", "abc", "kept", "proof.md")
        ledger = {("x.rs", "4:8"): item}
        pending = review.queue(bodies, {}, {"x.rs": "abc"})
        self.assertEqual([r[-2] for r in pending], ["pending", "pending"])
        ready = review.queue(bodies, ledger, {"x.rs": "abc"})
        self.assertEqual([r[-2] for r in ready], ["pending", "kept"])
        changed = review.queue(bodies, ledger, {"x.rs": "xyz"})
        self.assertEqual([r[-2] for r in changed], ["pending", "recheck"])
        with self.assertRaises(ValueError):
            review.inventory(io.StringIO(INVENTORY), {"x.rs": 60, "y.rs": 0})

    def test_each_reviewed_snapshot_is_explicit(self):
        bodies = review.inventory(io.StringIO(INVENTORY))
        key = ("x.rs", "4:8")
        ledger = {key: ("check", "abc,def", "kept", "proof.md")}
        for digest, decision in [("abc", "kept"), ("def", "kept"), ("ab", "recheck")]:
            self.assertEqual(review.queue(bodies, ledger, {"x.rs": digest})[-1][-2], decision)
        ledger[key] = ("other", "abc", "changed", "proof.md")
        self.assertEqual(review.queue(bodies, ledger, {"x.rs": "abc"})[-1][-2], "recheck")
