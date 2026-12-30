//! Android 15 r1 logical configuration for the session's native rotation,
//! one fullscreen activity, rectangular display and no system bars.
//! The app's compat factor applies later to client frames, never here.

use super::DisplayConfiguration;
use crate::android::activity::{
    configuration::{Configuration, LAYOUT_DIRECTION, Rect, WindowConfiguration},
    transaction::ActivityWindowInfo,
};
use std::io;

/// `WindowConfiguration`: a task that takes only a part of its display.
const WINDOWING_MODE_FREEFORM: i32 = 5;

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
/// floating task.
pub(crate) fn activity_within(
    global: &Configuration,
    size: [i32; 2],
    seq: i32,
) -> io::Result<Configuration> {
    task_configuration(global, size, seq, false)
}

pub(crate) fn task_configuration(
    global: &Configuration,
    size: [i32; 2],
    seq: i32,
    half_density: bool,
) -> io::Result<Configuration> {
    use crate::core::constants::android::resources::SCREEN_SIZE_MASK as SIZE;
    use crate::core::constants::android::resources::SCREEN_LONG_MASK as LONG;
    const NOT_LONG: i32 = 0x10;
    let [width, height] = size.map(|side| u32::try_from(side).unwrap_or(0));
    let density = u32::try_from(global.density_dpi).unwrap_or(0) / if half_density { 2 } else { 1 };
    let window = DisplayConfiguration::new(width, height, density)?;
    // A resize only returns the activity. Preserve its locale and input
    // settings without building a second, discarded global configuration.
    let mut activity = global.clone();
    window.configure_bounds(&mut activity)?;
    activity.window.max_bounds = global.window.bounds;
    // reduceScreenLayout: a window is never larger or longer than its display.
    let (own, all) = (activity.screen_layout, global.screen_layout);
    activity.screen_layout = (own & !(SIZE | LONG)) | (own & SIZE).min(all & SIZE);
    activity.screen_layout |= if all & LONG == NOT_LONG {
        NOT_LONG
    } else {
        own & LONG
    };
    Ok(standard_activity(activity, seq))
}

fn standard_activity(mut activity: Configuration, seq: i32) -> Configuration {
    activity.window.activity_type = 1; // ACTIVITY_TYPE_STANDARD
    activity.seq = seq;
    activity
}

/// What the process has while this Activity is its last one, as
/// `WindowProcessController` follows it: the resources of the application then
/// measure the window, and not the display around it.
pub(crate) fn process_configuration(global: &Configuration, activity: &Configuration) -> Configuration {
    let mut config = global.clone();
    if activity.window.bounds == global.window.bounds {
        return config;
    }
    config.screen_width_dp = activity.screen_width_dp;
    config.screen_height_dp = activity.screen_height_dp;
    config.smallest_screen_width_dp = activity.smallest_screen_width_dp;
    config.density_dpi = activity.density_dpi;
    config.compat_screen_width_dp = activity.compat_screen_width_dp;
    config.compat_screen_height_dp = activity.compat_screen_height_dp;
    config.compat_smallest_screen_width_dp = activity.compat_smallest_screen_width_dp;
    config.orientation = activity.orientation;
    config.screen_layout =
        (activity.screen_layout & !LAYOUT_DIRECTION) | (global.screen_layout & LAYOUT_DIRECTION);
    config.window = activity.window.clone();
    config.window.activity_type = global.window.activity_type;
    // r1 relayoutWindow stops asking when these bounds are the ones that the
    // Activity has, and then clamps the frame to them. The size comes from the
    // window here, before the configuration: it could never grow.
    config.window.windowing_mode = WINDOWING_MODE_FREEFORM;
    config
}

impl DisplayConfiguration {
    /// The compositor and activity owner independently verify the same launch.
    pub(crate) fn initial_layout(
        self,
        mut global: Configuration,
        seq: i32,
    ) -> io::Result<Fullscreen> {
        let Some(size) = self.initial_task else {
            return self.fullscreen(global, seq);
        };
        self.configure_bounds(&mut global)?;
        let activity = activity_within(&global, size, seq)?;
        Ok(Fullscreen { global, activity })
    }

    fn bounds(self) -> Rect {
        Rect {
            left: 0,
            top: 0,
            right: self.width as i32,
            bottom: self.height as i32,
        }
    }

    pub(crate) fn fullscreen(
        self,
        mut global: Configuration,
        activity_seq: i32,
    ) -> io::Result<Fullscreen> {
        self.configure_bounds(&mut global)?;
        let activity = standard_activity(global.clone(), activity_seq);
        Ok(Fullscreen { global, activity })
    }

    /// DisplayContent.computeScreenAppConfiguration. Non-display fields
    /// (locale, inputs, UI mode, asset and global sequences) belong to the
    /// session. All rotations have the same short edge without decor insets.
    fn configure_bounds(self, global: &mut Configuration) -> io::Result<()> {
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
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_screens_define_the_session_extent() {
        for (points, expected) in [
            (Some([1920, 1080]), [3840, 2160, 2]),
            (Some([3840, 2160]), [3840, 2160, 1]),
            (Some([2160, 3840]), [2160, 3840, 1]),
            (Some([u32::MAX, 2160]), [4096, 2160, 1]),
            (None, [3840, 2560, 2]),
        ] {
            let screen = DisplayConfiguration::desktop(points, 100, [300, 667]).unwrap();
            let extent = screen.desktop_extent().unwrap();
            assert_eq!(extent[2], expected[2]);
            assert!(extent[0] >= expected[0] && extent[1] >= expected[1]);
            let launch = screen.initial_layout(Configuration::default(), 1).unwrap();
            assert_eq!(launch.activity.window.bounds.right, 300 * expected[2] as i32);
            assert_eq!(launch.activity.window.bounds.bottom, 667 * expected[2] as i32);
            assert_eq!(launch.activity.screen_width_dp, 400);
            assert_eq!(screen.opening(), Some([300, 667]));
        }
        assert!(DisplayConfiguration::desktop(Some([0, 1080]), 100, [300, 667]).is_err());
        assert_eq!(
            DisplayConfiguration::new(1080, 2400, 420)
                .unwrap()
                .desktop_extent(),
            None
        );
    }

    #[test]
    fn desktop_zoom_survives_moving_to_a_new_4k_display() {
        for (zoom, width) in [(100, 400), (125, 320), (150, 267), (200, 200)] {
            let screen = DisplayConfiguration::desktop(Some([1470, 956]), zoom, [300, 667]).unwrap();
            let layout = screen.initial_layout(Configuration::default(), 1).unwrap();
            assert_eq!(layout.activity.screen_width_dp, width);
            let external = task_configuration(&layout.global, [300, 667], 2, true).unwrap();
            assert_eq!(external.screen_width_dp, width);
            let full = task_configuration(&layout.global, [3840, 2160], 3, true).unwrap();
            assert!(full.screen_width_dp > width);
            let back = task_configuration(&layout.global, [600, 1334], 4, false).unwrap();
            assert_eq!(back.screen_width_dp, width);
            assert_eq!(back.density_dpi, layout.activity.density_dpi);
        }
    }

    #[test]
    fn desktop_resize_preserves_density_height_and_resource_thresholds() {
        let layout = DisplayConfiguration::desktop(Some([1470, 956]), 100, [300, 667])
            .unwrap()
            .initial_layout(Configuration::default(), 1)
            .unwrap();
        let initial = layout.activity;
        assert_eq!(
            (initial.screen_width_dp, initial.screen_height_dp),
            (400, 889)
        );
        for (width, dp, smallest) in [(1440, 960, 889), (900, 600, 600), (600, 400, 400)] {
            let c = activity_within(&layout.global, [width, 1334], 2).unwrap();
            assert_eq!((c.screen_width_dp, c.screen_height_dp), (dp, 889));
            assert_eq!(c.smallest_screen_width_dp, smallest);
            assert_eq!(c.density_dpi, initial.density_dpi);
            assert_eq!(c.window.max_bounds, layout.global.window.bounds);
        }
    }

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
