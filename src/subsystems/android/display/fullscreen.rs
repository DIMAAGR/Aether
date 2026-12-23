//! Android 15 r1 logical configuration for the session's native rotation,
//! one fullscreen activity, rectangular display and no system bars.
//! The app's compat factor applies later to client frames, never here.

use super::DisplayConfiguration;
use crate::android::activity::{
    configuration::{Configuration, Rect, WindowConfiguration},
    transaction::ActivityWindowInfo,
};
use std::io;

pub(crate) struct Fullscreen {
    pub(crate) global: Configuration,
    pub(crate) activity: Configuration,
}

impl Fullscreen {
    pub(super) fn matches(&self, display: DisplayConfiguration) -> bool {
        self.global.window.bounds == display.bounds()
            && self.global.density_dpi == display.density_dpi as i32
    }

    pub(crate) fn window_info(&self) -> ActivityWindowInfo {
        ActivityWindowInfo {
            embedded: false,
            task_bounds: self.activity.window.bounds,
            task_fragment_bounds: self.activity.window.bounds,
        }
    }
}

// Configuration.resetScreenLayout then reduceScreenLayout. Preserve the
// session locale's layout direction. The display is not round.
fn screen_layout(current: i32, short: i32, long: i32) -> i32 {
    const DIRECTION: i32 = 0xc0;
    const RECTANGULAR: i32 = 0x100;
    const COMPAT_NEEDED: i32 = 0x1000_0000;
    let size = match (short, long) {
        (_, ..470) => 1,     // small
        (720.., 960..) => 4, // xlarge
        (480.., 640..) => 3, // large
        _ => 2,              // normal
    };
    let mut layout = (current & DIRECTION) | RECTANGULAR | size;
    layout |= if long >= 470 && long * 3 / 5 >= short - 1 {
        0x20
    } else {
        0x10
    };
    if long >= 470 && (short > 321 || long > 570) {
        layout |= COMPAT_NEEDED;
    }
    layout
}

/// The configuration of an Activity whose window takes only `size` of the
/// display, as `TaskFragment.computeConfigResourceOverrides` derives it for a
/// floating task. The process keeps the one of the display.
pub(crate) fn activity_within(
    global: &Configuration,
    size: [i32; 2],
    seq: i32,
) -> io::Result<Configuration> {
    const SIZE: i32 = 0x0f;
    const LONG: i32 = 0x30;
    const NOT_LONG: i32 = 0x10;
    let [width, height] = size.map(|side| u32::try_from(side).unwrap_or(0));
    let density = u32::try_from(global.density_dpi).unwrap_or(0);
    let window = DisplayConfiguration::new(width, height, density)?;
    let mut activity = window.fullscreen(global.clone(), seq)?.activity;
    activity.window.max_bounds = global.window.bounds;
    // reduceScreenLayout: a window is never larger or longer than its display.
    let (own, all) = (activity.screen_layout, global.screen_layout);
    activity.screen_layout = (own & !(SIZE | LONG)) | (own & SIZE).min(all & SIZE);
    activity.screen_layout |= if all & LONG == NOT_LONG {
        NOT_LONG
    } else {
        own & LONG
    };
    Ok(activity)
}

impl DisplayConfiguration {
    fn bounds(self) -> Rect {
        Rect {
            left: 0,
            top: 0,
            right: self.width as i32,
            bottom: self.height as i32,
        }
    }

    /// DisplayContent.computeScreenAppConfiguration. Non-display fields
    /// (locale, inputs, UI mode, asset and global sequences) belong to the
    /// session. All rotations have the same short edge without decor insets.
    pub(crate) fn fullscreen(
        self,
        mut global: Configuration,
        activity_seq: i32,
    ) -> io::Result<Fullscreen> {
        let density = self.density_dpi as f32 / 160.0;
        let dp = |px: u32| (px as f32 / density + 0.5) as i32;
        let w = dp(self.width);
        let h = dp(self.height);
        if w == 0 || h == 0 {
            return Err(io::ErrorKind::InvalidInput.into());
        }

        // CompatibilityInfo.computeCompatibleScaling for legacy screen
        // sizes. The two compat axes truncate, the minimum rounds from px.
        let short = self.width.min(self.height) as f32;
        let long = self.width.max(self.height) as f32;
        let normal_short = (320.0 * density + 0.5).floor();
        let aspect = (long / short).min(854.0 / 480.0);
        let normal_long = (normal_short * aspect + 0.5).floor();
        let scale = (short / normal_short).min(long / normal_long).max(1.0);
        global.screen_width_dp = w;
        global.screen_height_dp = h;
        global.smallest_screen_width_dp = w.min(h);
        global.density_dpi = self.density_dpi as i32;
        global.compat_screen_width_dp = (w as f32 / scale) as i32;
        global.compat_screen_height_dp = (h as f32 / scale) as i32;
        global.compat_smallest_screen_width_dp = (short / scale / density + 0.5) as i32;
        global.orientation = if w <= h { 1 } else { 2 };
        global.screen_layout = screen_layout(global.screen_layout, w.min(h), w.max(h));
        let bounds = self.bounds();
        global.window = WindowConfiguration {
            bounds,
            app_bounds: Some(bounds),
            max_bounds: bounds,
            windowing_mode: 1, // WINDOWING_MODE_FULLSCREEN
            ..Default::default()
        };
        let mut activity = global.clone();
        activity.window.activity_type = 1; // ACTIVITY_TYPE_STANDARD
        activity.seq = activity_seq;
        Ok(Fullscreen { global, activity })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn density_rotation_and_direction_belong_to_the_session() {
        let base = Configuration {
            locales: "ar".into(),
            screen_layout: 0x80,
            font_scale: 1.25,
            seq: 41,
            ..Default::default()
        };
        let landscape = DisplayConfiguration::new(1920, 1440, 320).unwrap();
        let layout = landscape.fullscreen(base, 73).unwrap();
        let c = &layout.global;
        assert_eq!(
            (
                c.screen_width_dp,
                c.screen_height_dp,
                c.smallest_screen_width_dp
            ),
            (960, 720, 720)
        );
        assert_eq!(c.orientation, 2);
        assert_eq!(c.screen_layout, 0x1000_0194);
        assert_eq!((c.seq, layout.activity.seq), (41, 73));
        assert_eq!(c.font_scale, 1.25);
        assert_eq!(c.locales, "ar");
        assert_eq!(layout.window_info().task_bounds.right, 1920);
        assert!(!layout.matches(DisplayConfiguration::new(1920, 1440, 160).unwrap()));
        let portrait = DisplayConfiguration::new(1440, 1920, 320)
            .unwrap()
            .fullscreen(c.clone(), 74)
            .unwrap();
        assert_eq!(portrait.global.orientation, 1);
        assert_eq!(
            portrait.global.compat_screen_height_dp,
            c.compat_screen_width_dp
        );
        assert_eq!(
            portrait.global.compat_smallest_screen_width_dp,
            c.compat_smallest_screen_width_dp
        );
    }

    #[test]
    fn screen_classes_use_android_dp_thresholds() {
        for (short, long, expected) in [
            (300, 469, 1),
            (300, 470, 2),
            (479, 640, 2),
            (480, 640, 3),
            (719, 960, 3),
            (720, 960, 4),
        ] {
            assert_eq!(screen_layout(0x1000_00ff, short, long) & 15, expected);
        }
        let small = DisplayConfiguration::new(240, 320, 160)
            .unwrap()
            .fullscreen(Configuration::default(), 1)
            .unwrap()
            .global;
        assert_eq!(small.compat_screen_width_dp, 240);
        assert_eq!(small.compat_screen_height_dp, 320);
        assert_eq!(small.screen_layout, 0x111);
        assert!(
            DisplayConfiguration::new(1, 320, 1280)
                .unwrap()
                .fullscreen(Configuration::default(), 1)
                .is_err()
        );
    }
}
