//! r1 `Configuration`, `WindowConfiguration` and `CompatibilityInfo`, as
//! their `writeToParcel` lay them out.
use crate::core::constants::android::permission as permission_names;
use crate::subsystems::android::binder::wire::{Reader, Writer};
use std::io::{self, ErrorKind};

fn bad() -> io::Error {
    ErrorKind::InvalidData.into()
}

#[cfg(test)]
pub(super) fn float(reader: &mut Reader<'_>) -> io::Result<f32> {
    Ok(f32::from_bits(reader.i32()? as u32))
}

pub(super) fn put_float(writer: &mut Writer, value: f32) {
    writer.f32(value);
}

/// `Parcel.writeTypedObject` presence.
#[cfg(test)]
pub(super) fn present(reader: &mut Reader<'_>) -> io::Result<bool> {
    match reader.i32()? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(bad()),
    }
}

/// `android.graphics.Rect`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Rect {
    pub(crate) left: i32,
    pub(crate) top: i32,
    pub(crate) right: i32,
    pub(crate) bottom: i32,
}

impl Rect {
    pub(crate) fn read(reader: &mut Reader<'_>) -> io::Result<Self> {
        Ok(Self {
            left: reader.i32()?,
            top: reader.i32()?,
            right: reader.i32()?,
            bottom: reader.i32()?,
        })
    }

    pub(crate) fn write(&self, writer: &mut Writer) {
        writer
            .i32(self.left)
            .i32(self.top)
            .i32(self.right)
            .i32(self.bottom);
    }
}

/// `android.app.WindowConfiguration`.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct WindowConfiguration {
    pub(crate) bounds: Rect,
    pub(crate) app_bounds: Option<Rect>,
    pub(crate) max_bounds: Rect,
    pub(crate) windowing_mode: i32,
    pub(crate) activity_type: i32,
    pub(crate) always_on_top: i32,
    pub(crate) rotation: i32,
    pub(crate) display_rotation: i32,
}

impl WindowConfiguration {
    #[cfg(test)]
    fn read(reader: &mut Reader<'_>) -> io::Result<Self> {
        Ok(Self {
            bounds: Rect::read(reader)?,
            app_bounds: present(reader)?.then(|| Rect::read(reader)).transpose()?,
            max_bounds: Rect::read(reader)?,
            windowing_mode: reader.i32()?,
            activity_type: reader.i32()?,
            always_on_top: reader.i32()?,
            rotation: reader.i32()?,
            display_rotation: reader.i32()?,
        })
    }

    fn write(&self, writer: &mut Writer) {
        self.bounds.write(writer);
        match &self.app_bounds {
            Some(bounds) => {
                writer.i32(1);
                bounds.write(writer);
            }
            None => {
                writer.i32(0);
            }
        }
        self.max_bounds.write(writer);
        writer
            .i32(self.windowing_mode)
            .i32(self.activity_type)
            .i32(self.always_on_top)
            .i32(self.rotation)
            .i32(self.display_rotation);
    }
}

/// `android.content.res.Configuration`.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Configuration {
    pub(crate) font_scale: f32,
    pub(crate) mcc: i32,
    pub(crate) mnc: i32,
    /// `LocaleList.toLanguageTags()`; r1 always writes a list.
    pub(crate) locales: String,
    pub(crate) user_set_locale: bool,
    pub(crate) touchscreen: i32,
    pub(crate) keyboard: i32,
    pub(crate) keyboard_hidden: i32,
    pub(crate) hard_keyboard_hidden: i32,
    pub(crate) navigation: i32,
    pub(crate) navigation_hidden: i32,
    pub(crate) orientation: i32,
    pub(crate) screen_layout: i32,
    pub(crate) color_mode: i32,
    pub(crate) ui_mode: i32,
    pub(crate) screen_width_dp: i32,
    pub(crate) screen_height_dp: i32,
    pub(crate) smallest_screen_width_dp: i32,
    pub(crate) density_dpi: i32,
    pub(crate) compat_screen_width_dp: i32,
    pub(crate) compat_screen_height_dp: i32,
    pub(crate) compat_smallest_screen_width_dp: i32,
    pub(crate) window: WindowConfiguration,
    pub(crate) assets_seq: i32,
    pub(crate) seq: i32,
    pub(crate) font_weight_adjustment: i32,
    pub(crate) grammatical_gender: i32,
}

/// `Configuration.SCREENLAYOUT_LAYOUTDIR_MASK`.
pub(crate) const LAYOUT_DIRECTION: i32 = 0xc0;

/// LocaleOverlayHelper places the override before the system languages.
pub(crate) fn locale_overlay(selected: &str, base: &str) -> String {
    let base = base.trim_end_matches(',');
    if base.is_empty() {
        return selected.to_owned();
    }
    let mut result = String::with_capacity(selected.len() + base.len() + 1);
    result.push_str(selected);
    for tag in base.split(',') {
        // Preserve malformed inner entries so Configuration rejects them.
        if tag != selected {
            result.push(',');
            result.push_str(tag);
        }
    }
    result
}

/// Inputs from the admitted package record and the session image. Never
/// allow an unfiltered global Configuration to supply an app's gender.
pub(crate) struct GrammaticalGender {
    pub(crate) application: i32,
    pub(crate) developer: i32,
}

impl GrammaticalGender {
    /// WindowProcessController.applyConfigGenderOverride, shared with
    /// ActivityRecord. Only an ordinary, fresh install is admitted here.
    pub(crate) fn for_app(
        &self,
        uid: i32,
        system_terms_enabled: bool,
        permissions: &crate::android::permissions::Permissions,
    ) -> io::Result<i32> {
        use crate::android::{
            package::app_info::APPLICATION_UIDS, permissions::PERMISSION_GRANTED,
        };
        let uid = u32::try_from(uid).map_err(|_| bad())?;
        if !APPLICATION_UIDS.contains(&uid) {
            return Err(ErrorKind::PermissionDenied.into());
        }
        match self.application {
            1..=3 => return Ok(self.application),
            0 => (),
            _ => return Err(bad()),
        }
        if system_terms_enabled
            && permissions.check(
                Some(permission_names::READ_SYSTEM_GRAMMATICAL_GENDER),
                uid,
                0,
                uid,
            )? == PERMISSION_GRANTED
        {
            // A grant alone cannot replace checkPermissionForDataDelivery.
            // Never inherit the user's value without that decision.
            return Err(ErrorKind::Unsupported.into());
        }
        match self.developer {
            0..=3 => Ok(self.developer),
            _ => Err(bad()),
        }
    }
}

/// ActivityManager.isLowRamDeviceStatic. Only a debuggable product can
/// select the developer override. A positive device flag is sufficient.
#[cfg(any(test, feature = "keystore"))]
pub(crate) fn low_ram(
    mut read: impl FnMut(&str) -> io::Result<Option<String>>,
    debuggable: impl FnOnce() -> io::Result<bool>,
) -> io::Result<bool> {
    let mut flag = |name: &str| -> io::Result<bool> {
        Ok(read(name)?
            .as_deref()
            .and_then(crate::android::properties::parse_bool)
            .unwrap_or(false))
    };
    Ok(flag("ro.config.low_ram")? || (debuggable()? && flag("debug.force_low_ram")?))
}

impl Configuration {
    /// Settings.System.adjustConfigurationForUser retains the inherited list
    /// only when the setting is absent. Accept canonical language[-region]
    /// tags for the r1 ULocale fast path. Other scripts need ICU resolution.
    pub(crate) fn apply_locales(
        &mut self,
        setting: Option<&str>,
        force_rtl: bool,
    ) -> io::Result<()> {
        let input = setting.unwrap_or(&self.locales).trim_end_matches(',');
        let mut locales = String::new();
        let mut rtl = force_rtl;
        if !input.is_empty() {
            let mut seen = std::collections::HashSet::new();
            let mut tags = input.split(',').peekable();
            while let Some(tag) = tags.next() {
                if !seen.insert(tag) {
                    continue;
                }
                let (language, region) = tag
                    .split_once('-')
                    .map_or((tag, None), |(l, r)| (l, Some(r)));
                if region
                    .is_some_and(|r| r.len() != 2 || !r.bytes().all(|b| b.is_ascii_uppercase()))
                {
                    return Err(ErrorKind::Unsupported.into());
                }
                let right_to_left = match language {
                    "ar" | "he" | "fa" => true,
                    "en" | "es" | "pt" | "zh" | "ja" | "ko" | "de" | "fr" | "it" | "ru" | "nl"
                    | "pl" | "th" | "tr" => false,
                    _ => return Err(ErrorKind::Unsupported.into()),
                };
                if locales.is_empty() {
                    rtl |= right_to_left;
                    // Reserve a short list after validation. Long inputs
                    // can be mostly duplicate tags.
                    locales.reserve(input.len().min(128));
                }
                locales.push_str(tag);
                // LocaleList appends according to the original position,
                // even when all remaining entries are duplicates.
                if tags.peek().is_some() {
                    locales.push(',');
                }
            }
        }
        self.screen_layout =
            (self.screen_layout & !LAYOUT_DIRECTION) | if rtl { 0x80 } else { 0x40 };
        self.locales = locales;
        Ok(())
    }

    /// Rectangular SDR product with no Android hardware input devices.
    /// Host window events do not advertise a physical touchscreen or keys.
    pub(crate) fn apply_visual_policy(
        &mut self,
        has_soft_input: bool,
        ui_mode_type: i32,
        night_mode: i32,
        power_save: bool,
    ) -> io::Result<()> {
        const NORMAL: i32 = 1;
        const NIGHT_NO: i32 = 0x10;
        const NIGHT_YES: i32 = 0x20;
        if ui_mode_type != NORMAL {
            return Err(ErrorKind::Unsupported.into());
        }
        // UiModeManagerService.updateConfigurationLocked. Twilight and
        // custom schedules need their own decision outside power save.
        let night = match (power_save, night_mode) {
            (true, _) | (false, 2) => NIGHT_YES,
            (false, 1) => NIGHT_NO,
            _ => return Err(ErrorKind::Unsupported.into()),
        };
        self.ui_mode = NORMAL | night;
        self.color_mode = 0x01 | 0x04; // WIDE_COLOR_GAMUT_NO | HDR_NO
        self.touchscreen = 1; // NOTOUCH
        self.keyboard = 1; // NOKEYS
        self.hard_keyboard_hidden = 2;
        self.keyboard_hidden = if has_soft_input { 1 } else { 2 };
        self.navigation = 1; // NONAV
        self.navigation_hidden = 2;
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn read(reader: &mut Reader<'_>) -> io::Result<Self> {
        let font_scale = float(reader)?;
        let mcc = reader.i32()?;
        let mnc = reader.i32()?;
        if !present(reader)? {
            return Err(bad());
        }
        let locales = reader.string8()?.ok_or_else(bad)?;
        Ok(Self {
            font_scale,
            mcc,
            mnc,
            locales,
            user_set_locale: present(reader)?,
            touchscreen: reader.i32()?,
            keyboard: reader.i32()?,
            keyboard_hidden: reader.i32()?,
            hard_keyboard_hidden: reader.i32()?,
            navigation: reader.i32()?,
            navigation_hidden: reader.i32()?,
            orientation: reader.i32()?,
            screen_layout: reader.i32()?,
            color_mode: reader.i32()?,
            ui_mode: reader.i32()?,
            screen_width_dp: reader.i32()?,
            screen_height_dp: reader.i32()?,
            smallest_screen_width_dp: reader.i32()?,
            density_dpi: reader.i32()?,
            compat_screen_width_dp: reader.i32()?,
            compat_screen_height_dp: reader.i32()?,
            compat_smallest_screen_width_dp: reader.i32()?,
            window: WindowConfiguration::read(reader)?,
            assets_seq: reader.i32()?,
            seq: reader.i32()?,
            font_weight_adjustment: reader.i32()?,
            grammatical_gender: reader.i32()?,
        })
    }

    pub(crate) fn write(&self, writer: &mut Writer) {
        put_float(writer, self.font_scale);
        writer.i32(self.mcc).i32(self.mnc).i32(1);
        writer.string8(Some(&self.locales));
        writer
            .i32(i32::from(self.user_set_locale))
            .i32(self.touchscreen)
            .i32(self.keyboard)
            .i32(self.keyboard_hidden)
            .i32(self.hard_keyboard_hidden)
            .i32(self.navigation)
            .i32(self.navigation_hidden)
            .i32(self.orientation)
            .i32(self.screen_layout)
            .i32(self.color_mode)
            .i32(self.ui_mode)
            .i32(self.screen_width_dp)
            .i32(self.screen_height_dp)
            .i32(self.smallest_screen_width_dp)
            .i32(self.density_dpi)
            .i32(self.compat_screen_width_dp)
            .i32(self.compat_screen_height_dp)
            .i32(self.compat_smallest_screen_width_dp);
        self.window.write(writer);
        writer
            .i32(self.assets_seq)
            .i32(self.seq)
            .i32(self.font_weight_adjustment)
            .i32(self.grammatical_gender);
    }
}

/// `android.content.res.CompatibilityInfo`.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct CompatibilityInfo {
    pub(crate) flags: i32,
    pub(crate) application_density: i32,
    pub(crate) application_scale: f32,
    pub(crate) application_inverted_scale: f32,
    pub(crate) application_density_scale: f32,
    pub(crate) application_density_inverted_scale: f32,
}

impl CompatibilityInfo {
    #[cfg(test)]
    pub(crate) fn read(reader: &mut Reader<'_>) -> io::Result<Self> {
        Ok(Self {
            flags: reader.i32()?,
            application_density: reader.i32()?,
            application_scale: float(reader)?,
            application_inverted_scale: float(reader)?,
            application_density_scale: float(reader)?,
            application_density_inverted_scale: float(reader)?,
        })
    }

    pub(crate) fn write(&self, writer: &mut Writer) {
        writer.i32(self.flags).i32(self.application_density);
        for value in [
            self.application_scale,
            self.application_inverted_scale,
            self.application_density_scale,
            self.application_density_inverted_scale,
        ] {
            put_float(writer, value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::android::{package::permission_decl::test_manifest, permissions::Permissions};

    #[test]
    fn low_ram_does_not_require_developer_properties_on_production_images() -> io::Result<()> {
        assert!(low_ram(|_| Ok(Some("yes".into())), || panic!())?);
        assert!(!low_ram(
            |name| {
                assert_eq!(name, "ro.config.low_ram");
                Ok(None)
            },
            || Ok(false)
        )?);
        for (value, expected) in [("1", true), ("off", false), ("TRUE", false)] {
            assert_eq!(
                low_ram(
                    |name| Ok((name == "debug.force_low_ram").then(|| value.into())),
                    || Ok(true)
                )?,
                expected
            );
        }
        assert!(low_ram(|_| Err(bad()), || panic!()).is_err());
        Ok(())
    }

    #[test]
    fn locale_projection_preserves_other_bits_and_uses_the_first_tag() {
        let mut c = Configuration {
            locales: "ar-EG".into(),
            screen_layout: 0x151,
            ..Default::default()
        };
        c.apply_locales(None, false).unwrap();
        assert_eq!(c.screen_layout, 0x191);
        assert_eq!(c.locales, "ar-EG");
        c.apply_locales(Some("pt-BR,ar,pt-BR"), false).unwrap();
        assert_eq!(c.locales, "pt-BR,ar,");
        assert_eq!(c.screen_layout, 0x151);
        let original = c.clone();
        for invalid in ["en-US,fa-Cyrl", "en_US", "pt-br", "en,,he"] {
            assert!(c.apply_locales(Some(invalid), false).is_err());
            assert_eq!(c, original);
        }
        c.apply_locales(Some(""), true).unwrap();
        assert!(c.locales.is_empty());
        assert_eq!(c.screen_layout, 0x191);
        c.apply_locales(None, false).unwrap();
        assert_eq!(c.screen_layout, 0x151);
    }

    #[test]
    fn visual_policy_uses_only_effective_input_and_night_state() {
        let mut c = Configuration::default();
        c.apply_visual_policy(false, 1, 1, false).unwrap();
        assert_eq!((c.ui_mode, c.color_mode, c.keyboard_hidden), (0x11, 5, 2));
        c.apply_visual_policy(true, 1, 2, false).unwrap();
        assert_eq!(
            (c.ui_mode, c.keyboard_hidden, c.hard_keyboard_hidden),
            (0x21, 1, 2)
        );
        c.apply_visual_policy(false, 1, 0, true).unwrap();
        assert_eq!(c.ui_mode, 0x21);
        let before = c.clone();
        for (mode, night) in [(1, 0), (1, 3), (4, 1)] {
            assert!(c.apply_visual_policy(true, mode, night, false).is_err());
            assert_eq!(c, before);
        }
    }

    #[test]
    fn gender_only_requires_permission_for_possible_system_inheritance() {
        let mut permissions = Permissions::default();
        let mut profile = GrammaticalGender {
            application: 2,
            developer: 1,
        };
        let mut enabled = true;
        assert_eq!(profile.for_app(10009, enabled, &permissions).unwrap(), 2);
        assert!(profile.for_app(1000, enabled, &permissions).is_err());
        profile.application = -1;
        assert!(profile.for_app(10009, enabled, &permissions).is_err());
        profile.application = 0;
        assert!(profile.for_app(10009, enabled, &permissions).is_err());
        enabled = false;
        assert_eq!(profile.for_app(10009, enabled, &permissions).unwrap(), 1);
        profile.developer = 4;
        assert!(profile.for_app(10009, enabled, &permissions).is_err());

        // Synthetic normal grant to exercise the boundary, not the r1 definition.
        let name = "android.permission.READ_SYSTEM_GRAMMATICAL_GENDER";
        let app = test_manifest("dev.app", 35, &[name], &[(name, 0)]);
        permissions
            .install(10009, &app, None, || Ok(vec![]))
            .unwrap();
        enabled = true;
        profile.developer = 0;
        assert_eq!(
            profile
                .for_app(10009, enabled, &permissions)
                .unwrap_err()
                .kind(),
            ErrorKind::Unsupported
        );
    }
}
