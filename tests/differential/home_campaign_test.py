"""Offline accounting and ordering tests, no emulator or hosted workers."""
import collections
from pathlib import Path
import runpy
import unittest

HERE = Path(__file__).parent
CAMPAIGN = runpy.run_path(str(HERE/"home_campaign.py"))
PROFILE = runpy.run_path(str(HERE/"home_profile.py"))
RESULTS = runpy.run_path(str(HERE/"home_results.py"))


class HomeCampaign(unittest.TestCase):
    def test_plan(self):
        plan = list(CAMPAIGN["plan"]())
        self.assertEqual(40,len(plan))
        for i in range(0,40,4):
            self.assertEqual(set(CAMPAIGN["VARIANTS"]),{r[0] for r in plan[i:i+4]})
        for mode in CAMPAIGN["VARIANTS"]:
            for opt in range(2):
                self.assertEqual(collections.Counter({True:3,False:2}),
                                 collections.Counter(c for m,o,c in plan if (m,o)==(mode,opt)))

    def test_wallpaper_pairs_hold_home_constant(self):
        plan = list(runpy.run_path(str(HERE / "wallpaper_campaign.py"))["plan"]())
        self.assertEqual(len(plan), 12)
        self.assertEqual(collections.Counter(mode for mode, _ in plan),
                         {"launch-app": 4, "window": 4, "transient": 2, "observe-locked": 2})
        for a, b in zip(plan[::2], plan[1::2]):
            self.assertEqual(a[0], b[0])
            self.assertEqual({a[1], b[1]}, {0, 1})

    def test_timing_across_timezone_switch_and_parallel_worker(self):
        def record(tid,token,text,hour=12):
            return f"12-15 {hour:02}:00:01.000 1 {tid} {token} SystemServerTiming: {text}"
        trace = "\n".join([record(1,"D","outer",9), record(1,"D","inner"),
                           record(2,"D","parallel"),record(2,"V","parallel took to complete: 70ms"),
                           record(1,"V","inner took to complete: 60ms"),
                           record(1,"V","outer took to complete: 100ms")])
        self.assertEqual({r[4]:r[-1] for r in PROFILE["spans"](trace)},
                         dict(outer=40,inner=60,parallel=70))

    def test_folded_excludes_children(self):
        tree = PROFILE["folded"]("Call graph:\n    5 Thread_1\n    + 4 wait  (in lib)\n    +   2 poll  (in lib)\n")
        self.assertEqual({("workers",):1,("workers","wait"):2,("workers","wait","poll"):2},tree)

    def test_exclude_failed_and_discontinuous_runs(self):
        base = dict(mode="window",opt=1,trace=1,gate="normal",clock_gap=0,first_ms=50)
        rows = [base,dict(base,gate="failed",first_ms=1),dict(base,clock_gap=1,first_ms=3)]
        stat, = RESULTS["summary"](rows)
        self.assertEqual((1,50),(stat["n"],stat["median"]))


if __name__ == "__main__":
    unittest.main()
