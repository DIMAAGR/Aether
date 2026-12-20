#!/usr/bin/env python3
"""AET-170: the visual harnesses derive extents from the app's compat scale."""
import unittest

from visual_cohort import initial_layout
from visual_regions import window_extent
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
