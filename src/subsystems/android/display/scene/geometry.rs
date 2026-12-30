//! Coordinates, compatibility scales and the supported window profiles.
use super::*;
use crate::core::constants::android::identity::{PLATFORM_PACKAGE, SYSTEM_UID};
use crate::core::constants::android::probe as probe_ids;

/// The r1 factor whose inverse a WindowInfo carries: 1 without scaling.
/// Dividing by it is exact where multiplying by the inverse is not.
pub(in super::super) fn compat_factor(inverse: f32) -> Option<f32> {
    if inverse == 1. {
        return Some(1.);
    }
    super::super::compatibility::SCALES
        .iter()
        .map(|&(_, factor)| factor)
        .find(|factor| 1. / factor == inverse)
}

/// The display as an app sees it at the `inverse` scale of its WindowInfo:
/// 1 without compatibility scaling, or the inverse of an r1 factor. The
/// rounding is r1's, half up (1080×2400 at 1/0.9 is 1200×2667).
pub(in super::super) fn app_extent(
    display: super::super::DisplayConfiguration,
    inverse: f32,
) -> Option<[i32; 2]> {
    compat_factor(inverse).map(|_| {
        [
            (display.width as f32 * inverse).round() as i32,
            (display.height as f32 * inverse).round() as i32,
        ]
    })
}

pub(super) fn contains_region(outer: [i32; 4], inner: [i32; 4]) -> bool {
    inner[0] >= outer[0]
        && inner[1] >= outer[1]
        && inner[2] <= outer[2]
        && inner[3] <= outer[3]
        && inner[0] < inner[2]
        && inner[1] < inner[3]
}

impl ManagedPose {
    pub(in super::super) fn content_origin(self, inset: i32) -> [f32; 2] {
        self.origin.map(|edge| edge + inset as f32 * self.scale)
    }
}

impl Channel {
    /// Content frame from the actual modal buffer, excluding surface insets.
    pub(in super::super) fn managed_frame(&self, extent: [i32; 2]) -> Option<[i32; 4]> {
        let inset = self.managed_popup?.inset;
        let pose = self.dialog?.managed_pose?;
        let [left, top] = pose.content_origin(inset);
        let w = extent[0].checked_sub(inset.checked_mul(2)?)?;
        let h = extent[1].checked_sub(inset.checked_mul(2)?)?;
        if w <= 0 || h <= 0 {
            return None;
        }
        // r1 Rect(FloatRect) rounds each transformed edge independently.
        Some(
            [
                left,
                top,
                left + w as f32 * pose.scale,
                top + h as f32 * pose.scale,
            ]
            .map(|edge| (edge + 0.5) as i32),
        )
    }
}

/// The two historical HOME window profiles observed in the original WMS.
pub(in super::super) fn home_window(uid: u32, package: &str, flags: i32) -> bool {
    matches!(
        (uid, package, flags as u32),
        (SYSTEM_UID, PLATFORM_PACKAGE, 0x1810120)
            | (probe_ids::HOME_UID, probe_ids::HOME, 0x80810120)
    )
}

pub(in super::super) fn historical_probe_window(uid: u32, package: &str, flags: i32) -> bool {
    uid == probe_ids::APP_UID && package == probe_ids::ACTIVITY && flags as u32 == 0x81810120
}
