//! Initial CoreSettingsObserver projection for the read-only session.
//! The ordinary app never receives the underlying tables or a way to query
//! additional keys. DeviceConfig overrides are resolved per observed key.
use super::{SettingsAuthority, Store};
use crate::android::activity::bind::CoreSetting;
use std::io;

/// Values supplied by framework-res and the product's generated text flags.
pub(crate) struct Defaults {
    pub(crate) ui_mode_type: i32,
    pub(crate) default_night_mode: i32,
    pub(crate) configurable_font_scale_default: bool,
    pub(crate) system_terms_enabled: bool,
    pub(crate) analog_clock_seconds_hand_fps: i32,
    pub(crate) no_break_no_hyphenation_span: bool,
    pub(crate) phrase_strict_fallback: bool,
    pub(crate) use_bounds_for_width: bool,
    pub(crate) fix_line_height_for_locale: bool,
    pub(crate) icu_bidi_migration: bool,
    pub(crate) fix_misaligned_context_menu: bool,
}

const SECURE_INTS: &[&str] = &[
    "long_press_timeout",
    "multi_press_timeout",
    "key_repeat_timeout",
    "key_repeat_delay",
    "stylus_pointer_icon_enabled",
];
const GLOBAL_INTS: &[&str] = &[
    "debug_view_attributes",
    "angle_gl_driver_all_angle",
    "enable_gpu_debug_layers",
    "updatable_driver_all_apps",
];
const GLOBAL_STRINGS: &[&str] = &[
    "debug_view_attributes_application_package",
    "angle_debug_package",
    "angle_gl_driver_selection_pkgs",
    "angle_gl_driver_selection_values",
    "angle_egl_features",
    "show_angle_in_use_dialog_box",
    "gpu_debug_app",
    "gpu_debug_layers",
    "gpu_debug_layers_gles",
    "gpu_debug_layer_app",
    "updatable_driver_production_opt_in_apps",
    "updatable_driver_prerelease_opt_in_apps",
    "updatable_driver_production_opt_out_apps",
    "updatable_driver_production_denylist",
    "updatable_driver_production_allowlist",
    "updatable_driver_production_denylists",
    "updatable_driver_sphal_libraries",
];

fn text(units: &[u16]) -> io::Result<String> {
    String::from_utf16(units).map_err(|_| io::ErrorKind::InvalidData.into())
}

// The admitted subset of Java Float.parseFloat. Keep hex, suffixes
// and non-finite values out of both projections until modelled.
fn decimal(s: &str) -> io::Result<f32> {
    s.trim_matches(|c: char| c <= ' ')
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or_else(|| io::ErrorKind::Unsupported.into())
}

fn integer(value: Option<&str>, default: i32) -> io::Result<i32> {
    // Java also accepts non-ASCII decimal digits.
    if value.is_some_and(|v| !v.is_ascii()) {
        return Err(io::ErrorKind::Unsupported.into());
    }
    Ok(value.and_then(|s| s.parse().ok()).unwrap_or(default))
}

enum Flag {
    Boolean(bool),
    Integer(i32),
    Float(f32),
}

impl Flag {
    fn resolve(self, raw: Option<&[u16]>) -> io::Result<CoreSetting> {
        let value = raw.map(text).transpose()?;
        let value = value.as_deref();
        Ok(match self {
            Self::Boolean(default) => CoreSetting::Integer(i32::from(
                value.map_or(default, |s| s.eq_ignore_ascii_case("true")),
            )),
            Self::Integer(default) => CoreSetting::Integer(integer(value, default)?),
            Self::Float(default) => {
                let number = value.map(decimal).transpose()?.unwrap_or(default);
                CoreSetting::Float(number)
            }
        })
    }
}

impl Store {
    pub(in crate::subsystems::android) fn int_setting(
        &self,
        name: &str,
        default: i32,
    ) -> io::Result<i32> {
        let value = self.get(name).map(text).transpose()?;
        integer(value.as_deref(), default)
    }

    fn float_setting(&self, name: &str) -> io::Result<Option<f32>> {
        self.get(name).map(|raw| decimal(&text(raw)?)).transpose()
    }

    pub(in crate::subsystems::android) fn velocity_tracker_strategy(&self) -> Option<&[u16]> {
        self.device_flag(
            &mut String::new(),
            "input_native_boot",
            "velocitytracker_strategy",
        )
    }

    // DeviceConfig.applyOverrides (r1) precedes typed conversion. A null
    // override leaves the stored value intact, but an empty string wins.
    fn device_flag(&self, key: &mut String, namespace: &str, name: &str) -> Option<&[u16]> {
        self.prefixed_flag(key, namespace, "", name)
    }

    fn prefixed_flag(
        &self,
        key: &mut String,
        namespace: &str,
        prefix: &str,
        name: &str,
    ) -> Option<&[u16]> {
        key.clear();
        key.reserve(super::OVERRIDES.len() + namespace.len() + 1 + prefix.len() + name.len());
        key.push_str(super::OVERRIDES);
        key.push_str(namespace);
        key.push(':');
        key.push_str(prefix);
        key.push_str(name);
        self.get(key).or_else(|| {
            key.clear();
            key.push_str(namespace);
            key.push('/');
            key.push_str(prefix);
            key.push_str(name);
            self.get(key)
        })
    }
}

/// One user snapshot. Only core is sent in the CoreSettingsObserver bundle.
#[cfg_attr(test, derive(Debug, PartialEq))]
pub(crate) struct BindingSettings {
    pub(crate) force_rtl: bool,
    pub(crate) system_locales: Option<String>,
    pub(crate) has_soft_input: bool,
    pub(crate) ui_mode_type: i32,
    pub(crate) night_mode: i32,
    pub(crate) core: Vec<(String, CoreSetting)>,
    pub(crate) font_scale: f32,
    pub(crate) font_weight_adjustment: i32,
    pub(crate) system_terms_enabled: bool,
}

impl SettingsAuthority {
    /// Settings.System.adjustConfigurationForUser. Only consult the device
    /// default if the user's scale does not determine the result.
    pub(crate) fn binding_settings(
        &self,
        secure: &Store,
        system: &Store,
        device: &Store,
        defaults: &Defaults,
    ) -> io::Result<BindingSettings> {
        let font_scale = match system.float_setting("font_scale")? {
            Some(scale) if scale >= 0. => scale,
            _ if defaults.configurable_font_scale_default => {
                system.float_setting("device_font_scale")?.unwrap_or(1.)
            }
            _ => 1.,
        };
        // UiModeManagerService only reads the user's night mode after
        // setup. PhoneWindowManager needs no IME identity, just presence.
        let night_mode = if secure.int_setting("user_setup_complete", 0)? == 1 {
            secure.int_setting("ui_night_mode", defaults.default_night_mode)?
        } else {
            defaults.default_night_mode
        };
        Ok(BindingSettings {
            // ActivityTaskManagerService.retrieveSettings takes the
            // decision from Global before Configuration.setLayoutDirection.
            force_rtl: self.global.int_setting("debug.force_rtl", 0)? != 0,
            system_locales: system.get("system_locales").map(text).transpose()?,
            has_soft_input: secure
                .get("default_input_method")
                .is_some_and(|v| !v.is_empty()),
            ui_mode_type: defaults.ui_mode_type,
            night_mode,
            core: self.core_settings(secure, system, device, defaults)?,
            font_scale,
            font_weight_adjustment: secure.int_setting("font_weight_adjustment", 0)?,
            system_terms_enabled: defaults.system_terms_enabled,
        })
    }

    /// Global setting for the window owner only, outside CoreSettingsObserver.
    pub(crate) fn animator_duration_scale(&self) -> io::Result<f32> {
        self.global
            .float_setting("animator_duration_scale")
            .map(|value| value.unwrap_or(1.0))
    }

    /// CoreSettingsObserver.populateSettings and populateSettingsFromDeviceConfig.
    fn core_settings(
        &self,
        secure: &Store,
        system: &Store,
        device: &Store,
        defaults: &Defaults,
    ) -> io::Result<Vec<(String, CoreSetting)>> {
        use Flag::{Boolean, Float, Integer};
        // Every successful projection includes the 18 widget and text
        // flags. Only the lookup key is scratch; output names are owned.
        let mut result = Vec::with_capacity(18);
        let mut lookup = String::new();
        for (table, keys) in [(secure, SECURE_INTS), (&self.global, GLOBAL_INTS)] {
            for &key in keys {
                if let Some(raw) = table.get(key) {
                    let number = text(raw)?.parse().map_err(|_| io::ErrorKind::InvalidData)?;
                    result.push((key.into(), CoreSetting::Integer(number)));
                }
            }
        }
        for (table, keys) in [
            (system, ["time_12_24"].as_slice()),
            (&self.global, GLOBAL_STRINGS),
        ] {
            for &key in keys {
                if let Some(raw) = table.get(key) {
                    result.push((key.into(), CoreSetting::String(raw.to_vec())));
                }
            }
        }

        // WidgetFlags uses a different name in DeviceConfig and in the bundle.
        for (name, default) in [
            ("enable_cursor_drag_from_anywhere", Boolean(true)),
            ("min_angle_from_vertical_to_start_cursor_drag", Integer(45)),
            ("finger_to_cursor_distance", Integer(-1)),
            ("enable_insertion_handle_gestures", Boolean(false)),
            ("insertion_handle_delta_height", Integer(25)),
            ("insertion_handle_opacity", Integer(50)),
            ("line_slop_ratio", Float(0.5)),
            ("enable_new_magnifier", Boolean(false)),
            ("magnifier_zoom_factor", Float(1.5)),
            ("magnifier_aspect_ratio", Float(5.5)),
        ] {
            let value = device.prefixed_flag(&mut lookup, "widget", "CursorControlFeature__", name);
            result.push((format!("widget__{name}"), default.resolve(value)?));
        }
        result.push((
            "widget__analog_clock_seconds_hand_fps".into(),
            Integer(defaults.analog_clock_seconds_hand_fps).resolve(device.device_flag(
                &mut lookup,
                "widget",
                "AnalogClockFeature__analog_clock_seconds_hand_fps",
            ))?,
        ));
        result.push((
            "text__enable_new_context_menu".into(),
            Boolean(true).resolve(device.device_flag(
                &mut lookup,
                "text",
                "TextEditing__enable_new_context_menu",
            ))?,
        ));
        for (name, default) in [
            (
                "no_break_no_hyphenation_span",
                defaults.no_break_no_hyphenation_span,
            ),
            ("phrase_strict_fallback", defaults.phrase_strict_fallback),
            ("use_bounds_for_width", defaults.use_bounds_for_width),
            (
                "fix_line_height_for_locale",
                defaults.fix_line_height_for_locale,
            ),
            ("icu_bidi_migration", defaults.icu_bidi_migration),
            (
                "fix_misaligned_context_menu",
                defaults.fix_misaligned_context_menu,
            ),
        ] {
            const PREFIX: &str = "com.android.text.flags.";
            let value = device.prefixed_flag(&mut lookup, "text", PREFIX, name);
            result.push((format!("text__{PREFIX}{name}"), Boolean(default).resolve(value)?));
        }
        Ok(result)
    }
}

#[cfg(test)]
pub(crate) fn captured_profile() -> Vec<(String, CoreSetting)> {
    captured_binding().core
}

#[cfg(test)]
pub(crate) fn captured_binding() -> BindingSettings {
    use super::table::store;
    let authority = SettingsAuthority::new(store(&[]), Box::new(|_| None));
    let secure = store(&[
        ("long_press_timeout", Some("400")),
        ("multi_press_timeout", Some("300")),
    ]);
    authority
        .binding_settings(&secure, &store(&[]), &store(&[]), &image_defaults())
        .unwrap()
}

pub(crate) fn image_defaults() -> Defaults {
    // framework-res 0x010e004b and FeatureFlagsImpl in the pinned framework.jar.
    Defaults {
        ui_mode_type: 1,       // framework-res config_defaultUiModeType
        default_night_mode: 1, // config_defaultNightMode
        configurable_font_scale_default: true,
        system_terms_enabled: true,
        analog_clock_seconds_hand_fps: 1,
        no_break_no_hyphenation_span: true,
        phrase_strict_fallback: true,
        use_bounds_for_width: true,
        fix_line_height_for_locale: true,
        icu_bidi_migration: true,
        fix_misaligned_context_menu: true,
    }
}

#[cfg(test)]
pub(crate) fn with_animator_scale(value: &str) -> SettingsAuthority {
    SettingsAuthority::new(
        super::table::store(&[("animator_duration_scale", Some(value))]),
        Box::new(|_| None),
    )
}

#[cfg(test)]
mod tests {
    use super::super::table::store;
    use super::*;
    use CoreSetting::{Float, Integer};
    use std::collections::BTreeMap;

    #[test]
    fn locales_distinguish_an_absent_user_setting_from_an_empty_list() {
        let authority = SettingsAuthority::new(
            store(&[("debug.force_rtl", Some("-1"))]),
            Box::new(|_| None),
        );
        let empty = store(&[]);
        for value in [None, Some(""), Some("pt-BR,en-US")] {
            let system = store(&[("system_locales", value)]);
            let binding = authority
                .binding_settings(&empty, &system, &empty, &image_defaults())
                .unwrap();
            assert!(binding.force_rtl);
            assert_eq!(binding.system_locales.as_deref(), value);
        }
    }

    #[test]
    fn only_completed_setup_selects_the_user_night_mode() {
        let authority = SettingsAuthority::new(store(&[]), Box::new(|_| None));
        let empty = store(&[]);
        let defaults = image_defaults();
        let resolve = |setup, night, ime| {
            let secure = store(&[
                ("user_setup_complete", setup),
                ("ui_night_mode", night),
                ("default_input_method", ime),
            ]);
            authority.binding_settings(&secure, &empty, &empty, &defaults)
        };
        let initial = resolve(None, Some("٢"), Some("")).unwrap();
        assert!(!initial.has_soft_input);
        assert_eq!((initial.ui_mode_type, initial.night_mode), (1, 1));
        let ready = resolve(Some("1"), Some("2"), Some("dev.app/.Ime")).unwrap();
        assert!(ready.has_soft_input);
        assert_eq!(ready.night_mode, 2);
        assert_eq!(ready.core, initial.core);
        assert!(resolve(Some("1"), Some("٢"), None).is_err());
        assert_eq!(resolve(Some("1"), None, None).unwrap().night_mode, 1);
    }

    #[test]
    fn font_preferences_are_per_user_and_do_not_extend_the_bundle() {
        let authority = SettingsAuthority::new(store(&[]), Box::new(|_| None));
        let mut defaults = image_defaults();
        let project = |user, device, weight, defaults: &Defaults| {
            authority.binding_settings(
                &store(&[
                    ("font_weight_adjustment", weight),
                    ("font_scale", Some("99")),
                ]),
                &store(&[
                    ("font_scale", user),
                    ("device_font_scale", device),
                    ("font_weight_adjustment", Some("99")),
                ]),
                &store(&[]),
                defaults,
            )
        };
        for (user, device, expected) in [
            (Some("1.25"), Some("bad"), 1.25),
            (Some("0"), Some("2"), 0.),
            (Some("-1"), Some("1.5"), 1.5),
            (None, None, 1.),
        ] {
            let result = project(user, device, Some("-100"), &defaults).unwrap();
            assert!(result.system_terms_enabled);
            assert_eq!(
                (result.font_scale, result.font_weight_adjustment),
                (expected, -100)
            );
            assert!(result.core.iter().all(|(name, _)| !matches!(
                name.as_str(),
                "font_scale" | "font_weight_adjustment" | "device_font_scale"
            )));
        }
        assert!(project(None, Some("NaN"), None, &defaults).is_err());
        assert!(project(Some("0x1p1"), None, None, &defaults).is_err());
        defaults.system_terms_enabled = false;
        defaults.configurable_font_scale_default = false;
        let result = project(None, Some("NaN"), Some("oops"), &defaults).unwrap();
        assert!(!result.system_terms_enabled);
        assert_eq!((result.font_scale, result.font_weight_adjustment), (1., 0));
    }

    #[test]
    fn animator_scale_is_independent_of_the_bind_bundle() {
        for (raw, expected) in [
            (None, 1.),
            (Some(" 0.75 "), 0.75),
            (Some("-2"), -2.),
            (Some("30"), 30.),
        ] {
            let authority = SettingsAuthority::new(
                store(&[("animator_duration_scale", raw)]),
                Box::new(|_| None),
            );
            assert_eq!(authority.animator_duration_scale().unwrap(), expected);
        }
        for raw in ["NaN", "Infinity", "1f", "broken"] {
            let authority = SettingsAuthority::new(
                store(&[("animator_duration_scale", Some(raw))]),
                Box::new(|_| None),
            );
            assert!(authority.animator_duration_scale().is_err());
            let empty = store(&[]);
            let bundle = authority
                .core_settings(&empty, &empty, &empty, &image_defaults())
                .unwrap();
            assert!(
                bundle
                    .iter()
                    .all(|(key, _)| key != "animator_duration_scale")
            );
        }
    }

    #[test]
    fn velocity_strategy_uses_only_input_native_boot_and_preserves_empty_overrides() {
        let key = "input_native_boot/velocitytracker_strategy";
        let local = "device_config_overrides/input_native_boot:velocitytracker_strategy";
        for (value, expected) in [(None, "lsq2"), (Some(""), ""), (Some("impulse"), "impulse")] {
            let config = store(&[
                (key, Some("lsq2")),
                (local, value),
                ("input/velocitytracker_strategy", Some("other")),
            ]);
            assert_eq!(
                config.velocity_tracker_strategy().unwrap(),
                expected.encode_utf16().collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn local_overrides_apply_before_conversion_only_for_the_observed_namespace() {
        let authority = SettingsAuthority::new(store(&[]), Box::new(|_| None));
        let device = store(&[
            ("widget/CursorControlFeature__line_slop_ratio", Some("bad")),
            (
                "device_config_overrides/widget:CursorControlFeature__line_slop_ratio",
                Some("0.625"),
            ),
            (
                "widget/CursorControlFeature__insertion_handle_opacity",
                Some("25"),
            ),
            (
                "device_config_overrides/widget:CursorControlFeature__insertion_handle_opacity",
                Some("bad"),
            ),
            (
                "device_config_overrides/widget:AnalogClockFeature__analog_clock_seconds_hand_fps",
                Some("31"),
            ),
            ("text/TextEditing__enable_new_context_menu", Some("true")),
            (
                "device_config_overrides/text:TextEditing__enable_new_context_menu",
                Some(""),
            ),
            (
                "text/com.android.text.flags.icu_bidi_migration",
                Some("false"),
            ),
            (
                "device_config_overrides/text:com.android.text.flags.icu_bidi_migration",
                None,
            ),
            (
                "device_config_overrides/textual:com.android.text.flags.icu_bidi_migration",
                Some("true"),
            ),
            ("device_config_overrides/text:unlisted", Some("true")),
        ]);
        let values: BTreeMap<_, _> = authority
            .core_settings(&store(&[]), &store(&[]), &device, &image_defaults())
            .unwrap()
            .into_iter()
            .collect();
        assert_eq!(values.len(), 18);
        assert_eq!(values["widget__line_slop_ratio"], Float(0.625));
        assert_eq!(values["widget__insertion_handle_opacity"], Integer(50));
        assert_eq!(values["widget__analog_clock_seconds_hand_fps"], Integer(31));
        assert_eq!(values["text__enable_new_context_menu"], Integer(0));
        assert_eq!(
            values["text__com.android.text.flags.icu_bidi_migration"],
            Integer(0)
        );
        assert!(authority.keys.iter().all(|keys| keys.get().is_none()));
        assert!(
            !authority
                .generations
                .as_ref()
                .unwrap()
                .iter()
                .any(|table| table.allocated())
        );
    }

    #[test]
    fn only_observed_keys_from_their_own_table_reach_the_app() {
        let global = store(&[
            ("long_press_timeout", Some("31")),
            ("debug_view_attributes", Some("1")),
            ("gpu_debug_app", Some("café")),
            ("unrelated", Some("private")),
        ]);
        let authority = SettingsAuthority::new(global, Box::new(|_| None));
        let secure = store(&[
            ("key_repeat_delay", Some("60")),
            ("multi_press_timeout", None),
        ]);
        let system = store(&[("time_12_24", Some("24")), ("key_repeat_delay", Some("12"))]);
        let device = store(&[
            ("widget/CursorControlFeature__line_slop_ratio", Some("0.75")),
            (
                "widget/CursorControlFeature__insertion_handle_opacity",
                Some("bad"),
            ),
            ("text/TextEditing__enable_new_context_menu", Some("false")),
            (
                "text/com.android.text.flags.icu_bidi_migration",
                Some("TRUE"),
            ),
        ]);
        let mut defaults = image_defaults();
        defaults.analog_clock_seconds_hand_fps = 17;
        defaults.icu_bidi_migration = false;
        defaults.phrase_strict_fallback = false;
        let rows = authority
            .core_settings(&secure, &system, &device, &defaults)
            .unwrap();
        let count = rows.len();
        let map: BTreeMap<_, _> = rows.into_iter().collect();
        assert_eq!(map.len(), count);
        assert_eq!(count, 22);
        assert!(
            !authority
                .generations
                .as_ref()
                .unwrap()
                .iter()
                .any(|table| table.allocated())
        );
        for missing in ["long_press_timeout", "multi_press_timeout", "unrelated"] {
            assert!(!map.contains_key(missing));
        }
        assert_eq!(map["key_repeat_delay"], Integer(60));
        assert_eq!(map["debug_view_attributes"], Integer(1));
        assert_eq!(
            map["time_12_24"],
            CoreSetting::String("24".encode_utf16().collect())
        );
        assert_eq!(
            map["gpu_debug_app"],
            CoreSetting::String("café".encode_utf16().collect())
        );
        assert_eq!(map["widget__line_slop_ratio"], Float(0.75));
        assert_eq!(map["widget__insertion_handle_opacity"], Integer(50));
        assert_eq!(map["widget__analog_clock_seconds_hand_fps"], Integer(17));
        assert_eq!(map["text__enable_new_context_menu"], Integer(0));
        assert_eq!(
            map["text__com.android.text.flags.icu_bidi_migration"],
            Integer(1)
        );
        assert_eq!(
            map["text__com.android.text.flags.phrase_strict_fallback"],
            Integer(0)
        );
    }

    #[test]
    fn invalid_table_integer_or_unmodelled_float_prevents_partial_answers() {
        let authority = SettingsAuthority::new(store(&[]), Box::new(|_| None));
        let empty = store(&[]);
        let bad = store(&[("long_press_timeout", Some("2147483648"))]);
        assert_eq!(
            authority
                .core_settings(&bad, &empty, &empty, &image_defaults())
                .unwrap_err()
                .kind(),
            io::ErrorKind::InvalidData
        );
        let hex = store(&[(
            "widget/CursorControlFeature__line_slop_ratio",
            Some("0x1.8p0"),
        )]);
        assert_eq!(
            authority
                .core_settings(&empty, &empty, &hex, &image_defaults())
                .unwrap_err()
                .kind(),
            io::ErrorKind::Unsupported
        );
    }
}
