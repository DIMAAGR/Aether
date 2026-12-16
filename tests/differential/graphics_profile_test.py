import unittest

from graphics_profile import MARKS, installed_start, main_spans, phases, preflight


class Clocks(unittest.TestCase):
    def setUp(self):
        self.events = [dict(event=k, monotonic_ns=(i+1)*10**6) for i,k in enumerate(MARKS)]

    def test_installed_clock_preserves_old_origin(self):
        sample = {"event": "session.prepare", "monotonic_ns": 9_000_000}
        session = {"metal.presented": 17.25}
        self.assertEqual(installed_start([sample], session), {})
        sample["core_uptime_ns"] = [1_000_000, 2_000_000, 4_000_000]
        self.assertEqual(installed_start([sample], session),
                         dict(catalog_ms=1, pre_spawn_ms=2, supervisor_ms=5, request_to_metal_ms=25.25))
        for invalid in ([1], [3, 2, 5], [0, 2, 3], [1, 2, 10_000_000], [1, 2, False]):
            sample["core_uptime_ns"] = invalid
            with self.assertRaises(ValueError):
                installed_start([sample], session)

    def test_nested_rounding_timezone_parallel_and_missing_begin(self):
        rows, gaps = main_spans("""12-16 12:00:00.000 8 8 D SystemServerTiming: StartServices
12-16 12:00:00.000 8 8 D PackageManagerTiming: inner
12-16 12:00:00.003 8 9 D ServiceTiming: parallel
12-16 09:00:00.006 8 8 V PackageManagerTiming: inner took to complete: 7ms
12-16 09:00:00.008 8 8 V ServiceTiming: absent took to complete: 2ms
12-16 09:00:00.010 8 8 V SystemServerTiming: StartServices took to complete: 10ms""")
        self.assertEqual(rows, [["StartServices", 10, None, 0], ["inner", 7, 7, 1]])
        self.assertEqual(gaps, [["ServiceTiming", "absent", 2]])

    def test_missing_child_end_invalidates_only_direct_parent(self):
        rows, gaps = main_spans("""12-16 12:00:00.000 8 8 D SystemServerTiming: StartServices
12-16 12:00:00.001 8 8 D ServiceTiming: outer
12-16 12:00:00.001 8 8 D ServiceTiming: child
12-16 12:00:00.006 8 8 V ServiceTiming: outer took to complete: 7ms
12-16 12:00:00.010 8 8 V SystemServerTiming: StartServices took to complete: 10ms""")
        self.assertEqual(rows, [["StartServices", 10, 3, 0], ["outer", 7, None, 1]])
        self.assertEqual(gaps, [["ServiceTiming", "child", None]])

    def test_preflight_separates_preparation_from_authority(self):
        names = ("managed.spawn", "package.preflight.ready", "launch.prepare", "shell.spawn",
                 "managed.services.observed", "direct.request", "activity.authorized", "activity.spawn")
        events = [dict(event=k, monotonic_ns=i*1000000) for i,k in enumerate(names)]
        self.assertEqual(preflight(events)["direct.request"], 5)
        for bad in (events[1:], events + events[:1], events[:4]+events[5:],
                    events[:4]+events[5:6]+events[4:5]+events[6:],
                    events[:-1]+[dict(event="activity.spawn", monotonic_ns=0)]):
            with self.assertRaises(ValueError):
                preflight(bad)

    def test_storage_dispatch_does_not_authorize_activity(self):
        names = ("managed.spawn", "package.preflight.ready", "launch.prepare", "shell.spawn",
                 "storage.dispatch.available", "direct.request", "storage.handler.ready",
                 "activity.idle.confirmed", "environment.admitted", "storage.admitted",
                 "activity.authorized", "activity.spawn")
        events = [dict(event=k, monotonic_ns=i*1000000) for i,k in enumerate(names)]
        self.assertEqual(preflight(events, dispatch=True)["activity.authorized"], 10)
        notice = dict(event="user.unlock.observed", monotonic_ns=7500000)
        valid = events[:8] + [notice] + events[8:]
        self.assertEqual(preflight(valid, dispatch=True, unlock=True)["user.unlock.observed"], 7.5)
        coupled = dict(event="core.visual.dispatch", monotonic_ns=7700000)
        current = valid[:9] + [coupled] + valid[9:]
        for rows in (current, current + [dict(event="zygote.boot_completed", monotonic_ns=13000000)]):
            preflight(rows, dispatch=True, unlock=True, coupled=True)
        acquired = dict(event="package.binder.acquired", monotonic_ns=3500000)
        online = [current[0], *current[2:4], acquired, *current[4:]]
        preflight(online, dispatch=True, unlock=True, coupled=True, binder=True)
        offer = dict(event="package.offers.observed", monotonic_ns=1000000)
        observed = online[:1] + [offer] + online[1:]
        preflight(observed, dispatch=True, unlock=True, coupled=True, binder=True, offers=True)
        audio = dict(event="audio.prepare", monotonic_ns=3200000)
        joined = observed[:4] + [audio] + observed[4:]
        preflight(joined, dispatch=True, unlock=True, coupled=True, binder=True, offers=True, independent=True)
        for bad in (observed, observed + [audio]):
            with self.assertRaises(ValueError):
                preflight(bad, dispatch=True, unlock=True, coupled=True, binder=True, offers=True, independent=True)
        for bad in (online, observed + [offer], [offer] + online):
            with self.assertRaises(ValueError):
                preflight(bad, dispatch=True, unlock=True, coupled=True, binder=True, offers=True)
        for bad in (current, online + [current[1]], online + [acquired], [acquired] + online):
            with self.assertRaises(ValueError):
                preflight(bad, dispatch=True, unlock=True, coupled=True, binder=True)
        for bad in (valid, [coupled] + valid, current + [coupled]):
            with self.assertRaises(ValueError):
                preflight(bad, dispatch=True, unlock=True, coupled=True)
        for bad in (events, valid + [notice], [notice] + events, events + [notice]):
            with self.assertRaises(ValueError):
                preflight(bad, dispatch=True, unlock=True)
        for i in range(len(names)):
            with self.assertRaises(ValueError):
                preflight(events[:i] + events[i+1:], dispatch=True)

    def test_correlated_receipt(self):
        result = phases(self.events, 8500000)
        self.assertEqual(7.5, result["metal.presented"])
        self.assertEqual(0, result["session.prepare"])

    def test_reject_ambiguous_or_foreign_receipt(self):
        for events, stamp in ((self.events, 0), (self.events, 11000000),
                              (self.events*2, 8500000), (self.events[:-1], 8500000)):
            with self.assertRaises((KeyError, ValueError)):
                phases(events, stamp)


if __name__ == "__main__":
    unittest.main()
