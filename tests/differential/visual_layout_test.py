#!/usr/bin/env python3
"""AET-170: the visual harnesses derive extents from the app's compat scale."""
import unittest

from visual_cohort import initial_layout
from visual_regions import window_extent, presentation_profile
from visual_frames import layout_sequence, whole_extent


def resizes(*sizes):
    return [(size, str(frame)) for frame, size in enumerate(sizes, 2)]


class VisualLayout(unittest.TestCase):
    def test_pixel_comparison_uses_one_presenter_extent(self):
        for size in ("1080x2400", "1200x2667"):
            marker = f"window=55 source=APK RGBX={size}\n"
            self.assertEqual(window_extent(marker + "revoked\n"), size)
            for invalid in ("", marker * 2, marker.replace("55", "0"), marker.replace("APK", "other")):
                with self.assertRaises(ValueError):
                    window_extent(invalid)

    def test_geometry_does_not_certify_lifecycle_or_pixels(self):
        trace = ("window backing scale=2.0\nwindow=9 source=APK RGBX=1271x2824\n"
                 "drawable dropped frame=1\npresented=2 time=5.5\n")
        allocator = ("allocator: allocated Layout { width: 1271, height: 2824, stride: 1272, "
                     f"format: 2, usage: 2355, size: {1272*2824*4} }}\n")
        profile = presentation_profile(trace, allocator)
        self.assertEqual(profile["first_receipt"], 2)
        self.assertFalse(profile["revoked"])
        self.assertTrue(presentation_profile(trace + "revoked\n", allocator)["revoked"])
        for bad in (trace.replace("time=5.5", "time=0"), trace.replace("1271", "1200"),
                    trace.replace("presented=", "panel receipt="), trace.replace("scale=2.0", "scale=0")):
            with self.assertRaises(ValueError):
                presentation_profile(bad, allocator)
        for bad in (allocator.replace("1272", "1271"), allocator.replace("format: 2", "format: 1")):
            with self.assertRaises(ValueError):
                presentation_profile(trace, bad)

    def test_whole_extent_is_the_display_at_an_r1_scale(self):
        for size in ("1080x2400", "1200x2667", "2160x4800"):
            self.assertTrue(whole_extent(size), size)
        for size in ("1200x2666", "1100x2400", "1200x1200"):
            self.assertFalse(whole_extent(size), size)

    def test_layout_sequence_follows_the_whole_width(self):
        self.assertTrue(layout_sequence(resizes("1200x1920", "1200x1200", "1200x750", "1200x2667")))
        self.assertTrue(layout_sequence(resizes("1080x1730", "1080x1080", "1080x680", "1080x2400")))
        for wrong in (("1200x1200", "1200x750", "1200x2666"),
                      ("1080x1080", "1080x680", "1200x2667"),
                      ("1200x1190", "1200x750", "1200x2667"),
                      ("1200x1200", "1200x1201", "1200x2667"),
                      ("1200x750", "1200x2667")):
            self.assertFalse(layout_sequence(resizes(*wrong)), wrong)

    def test_the_first_window_is_portrait_inside_the_whole_extent(self):
        self.assertTrue(initial_layout(resizes("1200x1920", "1200x2667")))
        self.assertTrue(initial_layout(resizes("1080x1730", "1080x2400")))
        self.assertFalse(initial_layout(resizes("1080x1920", "1200x2667")))
        self.assertFalse(initial_layout(resizes("1200x2667", "1200x2667")))


if __name__ == "__main__":
    unittest.main()
