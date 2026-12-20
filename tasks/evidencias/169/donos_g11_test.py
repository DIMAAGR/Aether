import unittest

from donos_g11 import check, components


class OwnerTests(unittest.TestCase):
    def setUp(self):
        ids = components()
        self.plan = dict(regime="hybrid", default_owner="system_server", transferred=[], partial=[],
                         eliminated=[ids["network_time_update_service"]],
                         unavailable=[ids["media.camera.proxy"]])
        absent = self.plan["eliminated"] + self.plan["unavailable"]
        self.plan["reasons"] = dict.fromkeys(absent, "product")
        self.plan["planned_default_owner"] = [value for value in ids.values() if value not in absent]
        self.offers = [dict(name=name, owner_pid=7) for name, value in ids.items() if value not in absent]

    def test_optional_classifier_and_reference(self):
        check(self.plan, 7, self.offers)
        classifier = components()["textclassification"]
        self.plan["regime"] = "systemserver"
        self.plan["planned_default_owner"].remove(classifier)
        self.plan["unavailable"].append(classifier)
        self.plan["reasons"][classifier] = "product"
        with self.assertRaises(ValueError):
            check(self.plan, 7, self.offers)
        check(self.plan, 7, [o for o in self.offers if o["name"] != "textclassification"])

    def test_bad_owner_missing_and_repeated_generation(self):
        for offers in [self.offers[1:], self.offers * 2,
                       self.offers + [dict(name="media.camera.proxy", owner_pid=7)]]:
            with self.assertRaises(ValueError):
                check(self.plan, 7, offers)
        self.offers[0]["owner_pid"] = 8
        with self.assertRaises(ValueError):
            check(self.plan, 7, self.offers)

    def test_input_has_one_managed_owner_and_no_implicit_transfer(self):
        rest = [o for o in self.offers if o["name"] != "input"]
        for pids in [[], [8], [7, 7], [7, 8]]:
            with self.assertRaisesRegex(ValueError, "input"):
                check(self.plan, 7, rest + [dict(name="input", owner_pid=pid) for pid in pids])

    def test_invalid_plan(self):
        for plan in [dict(self.plan, regime="quickcore"), dict(self.plan, reasons={}),
                     dict(self.plan, transferred=["activity"]), dict(self.plan, unavailable=[])]:
            with self.assertRaises(ValueError):
                check(plan, 7, self.offers)
        self.plan["planned_default_owner"].extend(self.plan["eliminated"])
        with self.assertRaises(ValueError):
            check(self.plan, 7, self.offers)
        del self.plan["planned_default_owner"]
        with self.assertRaises(ValueError):
            check(self.plan, 7, self.offers)


if __name__ == "__main__":
    unittest.main()
