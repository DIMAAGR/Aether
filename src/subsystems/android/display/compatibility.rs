//! CompatModePackages for the ordinary, non-TV display with no scale
//! provider or forced legacy mode. The scene consumes the same factors.
use crate::android::{
    activity::configuration::CompatibilityInfo,
    package::{parcel_info::ApplicationInfo, system_config::CompatChanges},
};
use std::io;

// r1 getScalingFactor checks the highest percentage first.
pub(super) const SCALES: [(i64, f32); 13] = [
    (182_811_243, 0.90),
    (189_969_734, 0.85),
    (176_926_753, 0.80),
    (189_969_779, 0.75),
    (176_926_829, 0.70),
    (189_969_744, 0.65),
    (176_926_771, 0.60),
    (189_970_036, 0.55),
    (176_926_741, 0.50),
    (189_969_782, 0.45),
    (189_970_038, 0.40),
    (189_969_749, 0.35),
    (189_970_040, 0.30),
];

impl CompatibilityInfo {
    /// DisplayMetrics.getDeviceDensity, unchanged after initialization in
    /// this profile. This is independent of Configuration.densityDpi.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "QuickCore session composition AET-169 G12")
    )]
    pub(crate) fn for_device(
        device_density: i32,
        app: &ApplicationInfo,
        changes: &CompatChanges,
    ) -> io::Result<CompatibilityInfo> {
        const DOWNSCALED: i64 = 168_419_799;
        const DOWNSCALED_INVERSE: i64 = 273_564_678;
        const NEVER_NEEDS_COMPAT: i32 = 4;
        const HAS_OVERRIDE_SCALING: i32 = 32;
        if device_density <= 0 || !changes.disabled.is_sorted() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        // As in r1, unknown changes are enabled. A missing profile is
        // rejected by the XML reader before this projection.
        let enabled = |id| changes.disabled.binary_search(&id).is_err();
        let inverse = enabled(DOWNSCALED_INVERSE);
        let mut scale = 1.;
        if (inverse || enabled(DOWNSCALED))
            && let Some(&(_, factor)) = SCALES.iter().find(|(id, _)| enabled(*id))
        {
            // The current compositor only supports the inverse path.
            if !inverse {
                return Err(io::ErrorKind::Unsupported.into());
            }
            scale = factor;
        }
        let flags = if scale != 1. {
            NEVER_NEEDS_COMPAT | HAS_OVERRIDE_SCALING
        } else if app.supports_native_display() {
            NEVER_NEEDS_COMPAT
        } else {
            return Err(io::ErrorKind::Unsupported.into());
        };
        let inverted = 1. / scale;
        Ok(CompatibilityInfo {
            flags,
            application_density: (device_density as f32 * inverted + 0.5) as i32,
            application_scale: scale,
            application_inverted_scale: inverted,
            application_density_scale: scale,
            application_density_inverted_scale: inverted,
        })
    }
}
