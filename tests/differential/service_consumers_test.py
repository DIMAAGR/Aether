"""Independent negative controls. No Android session required."""
import unittest

from service_consumers import APP, FLOW, activation, observations, offer, service, witness


class Consumers(unittest.TestCase):
    workers = {"activity-probe": 1, "managed": 2}
    call = dict(sender_pid=1, role=APP, code=4, us=10, delay_us=1, app=True)
    row = dict(name="demo", target="upstream", owner_pid=2, offered_us=9)

    def test_operation_vs_metadata(self):
        for code, expected in ((1598968902, []), (16777215, []), (4, [APP])):
            with self.subTest(code=code):
                result = offer(dict(self.row, first=[dict(self.call, code=code)]), self.workers)
                self.assertEqual(result["consumers"], expected)
        self.assertEqual(offer(dict(self.row, first=[]), self.workers)["classification"], "unknown")

    def test_invalid_provenance(self):
        row = dict(self.row, first=[self.call])
        for update in (dict(sender_pid=2), dict(role="shell"), dict(app=False),
                       dict(delay_us=2), dict(us=8, delay_us=-1)):
            with self.subTest(update=update), self.assertRaises(ValueError):
                offer(dict(row, first=[dict(self.call, **update)]), self.workers)
        for bad in (dict(row, owner_pid=7), dict(row, first=row["first"] * 2)):
            with self.assertRaises(ValueError):
                offer(bad, self.workers)

    def test_callback_is_not_start(self):
        result = service("sample", dict(target="host", starts=[], callbacks={"boot": [[6, 1, 3]]}))
        self.assertEqual((result["first_line"], result["callback_inclusive_ms"], result["starts"]), (6, 3, []))

    def test_flow(self):
        rows = [dict(event=e, monotonic_ns=i * 1000000) for i, e in enumerate(FLOW)]
        self.assertEqual(activation(rows)[1]["managed.spawn"], 1)
        for bad in (rows[:-1], rows + rows[:1], [dict(rows[0], monotonic_ns=9999999), *rows[1:]]):
            with self.assertRaises(ValueError):
                activation(bad)

    def test_effects(self):
        source = observations(self.workers)
        for file, index, bad in (("managed.stdout", 2, "uid=10008"),
                                 ("installer.stdout", 3, "wrong component"),
                                 ("activity-probe.stdout", -1, "missing destroy")):
            with self.subTest(file=file), self.assertRaises(ValueError):
                witness([bad], [source[file][index]])
        self.assertEqual(witness(["keep", "noise", "end"], ["keep", "end"])[1]["line"], 3)
        for bad in (["end", "keep"], ["keep", "end", "end"]):
            with self.assertRaises(ValueError):
                witness(bad, ["keep", "end"])


if __name__ == "__main__":
    unittest.main(verbosity=2)
