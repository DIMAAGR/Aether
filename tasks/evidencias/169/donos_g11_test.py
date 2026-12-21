from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from donos_g11 import ABSENT_EXCEPTION, ALTITUDE, APPSEARCH_MAINTENANCE, REFERENCE_ABSENCE, check, check_bench, components, failures


class OwnerTests(unittest.TestCase):
    def setUp(self):
        ids = components()
        self.plan = dict(regime="hybrid", default_owner="system_server", transferred=[], partial=[],
                         eliminated=[ids["network_time_update_service"]],
                         unavailable=[ids["media.camera.proxy"]])
        absent = self.plan["eliminated"] + self.plan["unavailable"]
        self.plan["reasons"] = {ids["network_time_update_service"]: "macos_clock_discipline",
                                ids["media.camera.proxy"]: "no_camera_provider"}
        self.plan["planned_default_owner"] = [value for value in ids.values() if value not in absent]
        self.offers = [dict(name=name, owner_pid=7) for name, value in ids.items() if value not in absent]

    def test_optional_classifier_and_reference(self):
        check(self.plan, 7, self.offers, [], [])
        classifier = components()["textclassification"]
        self.plan["regime"] = "systemserver"
        self.plan["planned_default_owner"].remove(classifier)
        self.plan["unavailable"].append(classifier)
        self.plan["reasons"][classifier] = "disabled_by_visual_profile"
        with self.assertRaises(ValueError):
            check(self.plan, 7, self.offers, [], [])
        check(self.plan, 7, [o for o in self.offers if o["name"] != "textclassification"], [], [])

    def test_bad_owner_missing_and_repeated_generation(self):
        for offers in [self.offers[1:], self.offers * 2,
                       self.offers + [dict(name="media.camera.proxy", owner_pid=7)]]:
            with self.assertRaises(ValueError):
                check(self.plan, 7, offers, [], [])
        self.offers[0]["owner_pid"] = 8
        with self.assertRaises(ValueError):
            check(self.plan, 7, self.offers, [], [])

    def test_input_has_one_managed_owner_and_no_implicit_transfer(self):
        rest = [o for o in self.offers if o["name"] != "input"]
        for pids in [[], [8], [7, 7], [7, 8]]:
            with self.assertRaisesRegex(ValueError, "input"):
                check(self.plan, 7, rest + [dict(name="input", owner_pid=pid) for pid in pids], [], [])

    def test_hardware_service_needs_one_managed_offer_even_without_a_hal(self):
        name = "hardware_properties"
        other = [o for o in self.offers if o["name"] != name]
        for pids in [[], [8], [7, 7]]:
            with self.assertRaisesRegex(ValueError, name):
                check(self.plan, 7, other + [dict(name=name, owner_pid=pid) for pid in pids], [], [])

    def test_altitude_uses_the_scoped_dex_publication(self):
        self.assertEqual(components()[ALTITUDE], "com.android.server.location.altitude.AltitudeService")
        for pids in [[], [7, 7], [8]]:
            rest = [o for o in self.offers if o["name"] != ALTITUDE]
            with self.assertRaisesRegex(ValueError, "IAltitudeService"):
                check(self.plan, 7, rest + [dict(name=ALTITUDE, owner_pid=pid) for pid in pids], [], [])

    def test_managed_failures_survive_valid_offers(self):
        lines = ["12-20 01:00:00.000 8 9 E SystemServer: BOOT FAILURE other session",
                 "12-20 01:00:00.001 7 9 E SystemServer: BOOT FAILURE making Display Manager Service ready",
                 "12-20 01:00:00.002 7 7 E SystemServer: Failure starting HardwarePropertiesManagerService",
                 "12-20 01:00:00.003 7 7 E SystemServer: BOOT FAILURE unknown component",
                 "12-20 01:00:00.004 7 7 I SystemServer: System now ready"]
        errors = failures(lines, 7)
        self.assertEqual([(line, tid) for line, tid, _ in errors], [(2, 9), (3, 7), (4, 7)])
        with self.assertRaisesRegex(ValueError, "3 failures"):
            check(self.plan, 7, self.offers, errors, [])
        self.assertEqual(failures(lines[-1:], 7), [])
        for missing in [[], lines[:1]]:
            with self.assertRaises(ValueError):
                failures(missing, 7)

    def test_secondary_owners_and_async_failures_are_independent(self):
        for name in ("audio", "app_search", "netstats", "reboot_readiness"):
            rest = [o for o in self.offers if o["name"] != name]
            for pids in ([], [8], [7, 7]):
                offers = rest + [dict(name=name, owner_pid=pid) for pid in pids]
                with self.assertRaisesRegex(ValueError, name):
                    check(self.plan, 7, offers, [], [])
        logs = ["12-20 01:00:00.001 7 7 I SystemServer: System now ready",
                "12-20 01:00:00.002 6 9 E AppSearchManagerService: Unable to prune packages for 0",
                "12-20 01:00:00.003 7 9 E AppSearchManagerService: Unable to prune packages for 0"]
        errors = failures(logs, 7)
        self.assertEqual(errors, [(3, 9, "AppSearch: package pruning failed")])
        with self.assertRaisesRegex(ValueError, "1 failures"):
            check(self.plan, 7, self.offers, errors, [])
        with self.assertRaisesRegex(ValueError, "1 fatal"):
            check(self.plan, 7, self.offers, [], [("JNI fatal", "managed.stderr", 2)])

    def test_appsearch_maintenance_failure_is_bound_to_the_managed_pid(self):
        logs = ["12-20 01:00:00.001 7 7 I SystemServer: System now ready",
                "12-20 01:00:00.002 6 9 E AppSearchManagerService: Unable to schedule fully persist job for 0",
                "12-20 01:00:00.003 7 9 I AppSearchManagerService: Unable to schedule fully persist job for 0",
                "12-20 01:00:00.004 7 9 E AppSearchManagerService: Unable to schedule fully persist job for 0"]
        self.assertEqual(failures(logs[:3], 7), [])
        errors = failures(logs, 7)
        self.assertEqual(errors, [(4, 9, "AppSearch: maintenance scheduling failed")])
        with self.assertRaisesRegex(ValueError, "1 failures"):
            check(self.plan, 7, self.offers, errors, [])

    def test_only_exact_declared_reference_component_absence_is_reconciled(self):
        ready = "12-20 01:00:00.001 7 7 I SystemServer: System now ready"
        marker = "12-20 01:00:00.002 7 9 E AppSearchManagerService: Unable to schedule fully persist job for 0"
        exception = "12-20 01:00:00.002 7 9 E AppSearchManagerService: " + ABSENT_EXCEPTION
        known = failures([ready, marker, exception], 7)
        self.assertEqual(known, [(2, 9, REFERENCE_ABSENCE)])
        with self.assertRaisesRegex(ValueError, "1 failures"):
            check(self.plan, 7, self.offers, known, [])
        self.plan["reference_absent_components"] = [APPSEARCH_MAINTENANCE]
        check(self.plan, 7, self.offers, known, [])
        for other in (exception.replace("7 9", "8 9"), exception.replace("7 9", "7 8"),
                      exception.replace("AppSearchMaintenanceService}", "ForeignJobService}"),
                      exception.replace(" E AppSearch", " I AppSearch"), "other log"):
            unresolved = failures([ready, marker, other], 7)
            with self.assertRaisesRegex(ValueError, "1 failures"):
                check(self.plan, 7, self.offers, unresolved, [])
        with self.assertRaisesRegex(ValueError, "1 failures"):
            check(self.plan, 7, self.offers, failures([ready, marker.replace("for 0", "for 1"), exception], 7), [])
        with self.assertRaisesRegex(ValueError, "1 fatal"):
            check(self.plan, 7, self.offers, known, [("JNI fatal", "managed.stderr", 3)])
        self.plan["reference_absent_components"] *= 2
        with self.assertRaisesRegex(ValueError, "unexpected reference component absence"):
            check(self.plan, 7, self.offers, known, [])

    def test_series_needs_attach_from_the_same_managed_app(self):
        for offer in self.offers:
            if offer["name"] == "activity":
                offer["first"] = [dict(app=True, sender_pid=9, code=25)]
        with patch("donos_g11.observed", return_value=(7, self.offers, [])):
            check_bench(None, self.plan, 8, 9, 88)
            for cli, app in ((8, 10), (7, 9), (8, 8)):
                with self.assertRaises(ValueError):
                    check_bench(None, self.plan, cli, app, 88)
        with patch("donos_g11.observed", return_value=(7, self.offers, ["BOOT FAILURE"])):
            with self.assertRaises(ValueError):
                check_bench(None, self.plan, 8, 9, 88)

    def test_direct_offers_must_belong_to_cli_and_match_the_manifest(self):
        profile = ["input", "network_management", "audio", "content"]
        plan = dict(regime="quickcore", default_owner="quickcore", transferred=[],
                    planned_default_owner=[], facade_offers=profile)
        names = ["activity", "activity_task", "display", "package", "user", "window", *profile]
        records = "".join(f"binder-offer us=1 pid=8 name={name}\n" for name in names)
        records += "binder-first us=2 pid=9 role=app name=activity code=25 since_offer_us=1\n"
        with tempfile.TemporaryDirectory() as tmp:
            session = Path(tmp)
            events = session / "activation.jsonl"
            spawn = '{"event":"activity.spawn","monotonic_ns":1,"pid":9}\n'
            reaped = '{"event":"activity.reaped","monotonic_ns":2,"pid":9}\n'
            terminal = '{"event":"session.core.collected","monotonic_ns":3}\n'
            valid = spawn + reaped + terminal
            events.write_text(valid)
            log = session / "authority.stderr"
            log.write_text(records)
            check_bench(session, plan, 8, 9, 87)
            with self.assertRaisesRegex(ValueError, "unexpected direct facade profile"):
                check_bench(session, plan, 8, 9, 88)
            new_plan = dict(plan, facade_offers=profile + ["vibrator_manager"])
            new_offer = "binder-offer us=1 pid=8 name=vibrator_manager\n"
            log.write_text(records + new_offer)
            check_bench(session, new_plan, 8, 9, 88)
            with self.assertRaisesRegex(ValueError, "unexpected direct facade profile"):
                check_bench(session, new_plan, 8, 9, 87)
            for altered in (records, records + new_offer.replace("pid=8", "pid=7")):
                log.write_text(altered)
                with self.assertRaisesRegex(ValueError, "vibrator_manager"):
                    check_bench(session, new_plan, 8, 9, 88)
            log.write_text(records + new_offer + new_offer)
            with self.assertRaisesRegex(ValueError, "ambiguous service generation"):
                check_bench(session, new_plan, 8, 9, 88)
            log.write_text(records + new_offer)
            with self.assertRaisesRegex(ValueError, "unexpected direct facade profile"):
                check_bench(session, new_plan, 8, 9, 90)
            clipboard_plan = dict(new_plan, facade_offers=new_plan["facade_offers"] + ["clipboard"])
            clipboard_offer = "binder-offer us=1 pid=8 name=clipboard\n"
            log.write_text(records + new_offer + clipboard_offer)
            check_bench(session, clipboard_plan, 8, 9, 90)
            for altered in (records + new_offer, records + new_offer + clipboard_offer.replace("pid=8", "pid=7")):
                log.write_text(altered)
                with self.assertRaisesRegex(ValueError, "clipboard"):
                    check_bench(session, clipboard_plan, 8, 9, 90)
            text_plan = dict(clipboard_plan, facade_offers=clipboard_plan["facade_offers"] + ["notification"])
            text_offer = "binder-offer us=1 pid=8 name=notification\n"
            before = records + new_offer + clipboard_offer
            log.write_text(before + text_offer)
            check_bench(session, text_plan, 8, 9, 98)
            for old, version in ((clipboard_plan, 98), (text_plan, 97)):
                with self.assertRaisesRegex(ValueError, "unexpected direct facade profile"):
                    check_bench(session, old, 8, 9, version)
            for altered in (before, before + text_offer.replace("pid=8", "pid=7")):
                log.write_text(altered)
                with self.assertRaisesRegex(ValueError, "notification"):
                    check_bench(session, text_plan, 8, 9, 98)
            log.write_text(records)
            for name in ("tethering", "reboot_readiness", "netstats"):
                offer = f"binder-offer us=1 pid=8 name={name}\n"
                log.write_text(offer + records)
                with self.assertRaisesRegex(ValueError, "premature"):
                    check_bench(session, plan, 8, 9, 87)
                log.write_text(records + offer.replace("us=1", "us=3"))
                check_bench(session, plan, 8, 9, 87)
            for change in (records.replace("pid=9", "pid=10"), records.replace("code=25", "code=26"),
                           records.replace("pid=8 name=input", "pid=7 name=input"),
                           records + "binder-offer us=3 pid=8 name=input\n",
                           records + "binder-offer us=3 pid=8 name=connectivity\n"):
                log.write_text(change)
                with self.assertRaises(ValueError):
                    check_bench(session, plan, 8, 9, 87)
            log.write_text(records)
            for invalid in ('{"event":"managed.spawn"}\n' + valid, terminal,
                            spawn + terminal, spawn + valid, valid + reaped,
                            reaped + spawn + terminal, valid.replace('"pid":9', '"pid":8', 1),
                            valid.replace('ns":2', 'ns":4'), valid.replace('ns":2', 'ns":null'),
                            spawn + reaped.replace('"pid":9', '"pid":8') + terminal):
                events.write_text(invalid)
                with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                    check_bench(session, plan, 8, 9, 87)

    def test_invalid_plan(self):
        for plan in [dict(self.plan, regime="quickcore"), dict(self.plan, reasons={}),
                     dict(self.plan, reasons=dict.fromkeys(self.plan["reasons"], "unknown")),
                     dict(self.plan, transferred=["activity"]), dict(self.plan, unavailable=[])]:
            with self.assertRaises(ValueError):
                check(plan, 7, self.offers, [], [])
        self.plan["planned_default_owner"].extend(self.plan["eliminated"])
        with self.assertRaises(ValueError):
            check(self.plan, 7, self.offers, [], [])
        del self.plan["planned_default_owner"]
        with self.assertRaises(ValueError):
            check(self.plan, 7, self.offers, [], [])


if __name__ == "__main__":
    unittest.main()
