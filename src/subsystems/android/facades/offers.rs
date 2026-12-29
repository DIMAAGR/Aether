//! Settings, discovery and transaction checks must use the same profile.
use super::*;

impl Profile {
    #[cfg(feature = "keystore")]
    pub(crate) fn read(
        secure: &super::super::settings::Store,
        global: &super::super::settings::Store,
        system: &super::super::settings::Store,
        ime_selected: bool,
    ) -> Self {
        let configured = |store: &super::super::settings::Store, key: &str| {
            store.get(key).is_some_and(|v| !v.is_empty())
        };
        Self {
            ime_selected,
            sound_effects: system
                .int_setting("sound_effects_enabled", 0)
                .is_ok_and(|n| n != 0),
            custom_accessibility: configured(secure, "enabled_accessibility_services")
                || [
                    "accessibility_enabled",
                    "touch_exploration_enabled",
                    "accessibility_interactive_ui_timeout_ms",
                    "accessibility_non_interactive_ui_timeout_ms",
                ]
                .iter()
                .any(|key| {
                    secure
                        .get(key)
                        .is_some_and(|v| !v.is_empty() && v != [u16::from(b'0')])
                }),
            global_proxy: [
                "global_http_proxy_host",
                "global_proxy_pac_url",
                "http_proxy",
            ]
            .iter()
            .any(|key| configured(global, key)),
            voice_selected: configured(secure, "voice_interaction_service"),
        }
    }

    pub(crate) fn offers(self) -> impl Iterator<Item = (&'static str, u64)> {
        [
            ("accessibility", ACCESSIBILITY_NODE),
            ("input_method", INPUT_METHOD_NODE),
            ("connectivity", CONNECTIVITY_NODE),
            ("network_management", NETWORK_MANAGEMENT_NODE),
            ("voiceinteraction", VOICE_INTERACTION_NODE),
            ("audio", AUDIO_NODE),
            ("input", INPUT_NODE),
            ("content", CONTENT_NODE),
            ("vibrator_manager", VIBRATOR_MANAGER_NODE),
            ("clipboard", CLIPBOARD_NODE),
            ("notification", NOTIFICATION_NODE),
            ("appops", APP_OPS_NODE),
            ("jobscheduler", JOBS_NODE),
            ("alarm", ALARM_NODE),
            ("power", POWER_NODE),
            ("deviceidle", DEVICE_IDLE_NODE),
            ("thermalservice", THERMAL_NODE),
            ("shortcut", SHORTCUT_NODE),
            ("appwidget", APP_WIDGET_NODE),
            ("uri_grants", URI_GRANTS_NODE),
            ("locale", LOCALE_NODE),
            ("permissionmgr", PERMISSION_MANAGER_NODE),
            ("uimode", UI_MODE_NODE),
            ("textservices", SPELLING_NODE),
            ("sensorservice", SENSOR_NODE),
            ("media_session", MEDIA_SESSION_NODE),
            ("permission_checker", PERMISSION_CHECKER_NODE),
            ("servicediscovery", DISCOVERY_NODE),
            ("account", ACCOUNT_NODE),
            ("webviewupdate", WEB_UPDATE_NODE),
        ]
        .into_iter()
        .chain(absent::offers())
        .filter(move |&(_, node)| self.supports(node))
    }

    pub(super) fn supports(self, node: u64) -> bool {
        match node {
            ACCESSIBILITY_NODE => !self.custom_accessibility,
            INPUT_METHOD_NODE => !self.ime_selected,
            CONNECTIVITY_NODE => !self.global_proxy,
            NETWORK_MANAGEMENT_NODE
            | AUDIO_NODE
            | INPUT_NODE
            | CONTENT_NODE
            | VIBRATOR_MANAGER_NODE
            | CLIPBOARD_NODE
            | NOTIFICATION_NODE
            | APP_OPS_NODE
            | JOBS_NODE
            | ALARM_NODE
            | POWER_NODE
            | DEVICE_IDLE_NODE
            | THERMAL_NODE
            | SHORTCUT_NODE
            | URI_GRANTS_NODE
            | ALARM_COMPLETE_NODE
            | APP_WIDGET_NODE
            | LOCALE_NODE
            | UI_MODE_NODE
            | SPELLING_NODE
            | SENSOR_NODE
            | MEDIA_SESSION_NODE
            | DISCOVERY_NODE
            | ACCOUNT_NODE
            | WEB_UPDATE_NODE
            | PERMISSION_CHECKER_NODE
            | PERMISSION_MANAGER_NODE => true,
            VOICE_INTERACTION_NODE => !self.voice_selected,
            _ => {
                media_session::owns(node)
                    || discovery::owns(node)
                    || absent::descriptor(node).is_some()
            }
        }
    }
}

/// `TypedValue.complexToDimensionPixelSize` for a dimension in dp.
pub(super) fn pixel_size(dp: f32, density_dpi: u32) -> i32 {
    let pixels = dp * (density_dpi as f32 / 160.0);
    let rounded = (pixels + 0.5) as i32;
    if rounded == 0 && dp > 0.0 { 1 } else { rounded }
}

/// An `IInputMethodClient` its process registered with `addClient`.

pub(super) fn descriptor(node: u64) -> Option<&'static str> {
    match node {
        ACCESSIBILITY_NODE => Some(ACCESSIBILITY),
        INPUT_METHOD_NODE => Some(INPUT_METHOD),
        CONNECTIVITY_NODE => Some(CONNECTIVITY),
        NETWORK_MANAGEMENT_NODE => Some(NETWORK_MANAGEMENT),
        VOICE_INTERACTION_NODE => Some(VOICE_INTERACTION),
        AUDIO_NODE => Some(AUDIO),
        INPUT_NODE => Some(INPUT),
        CONTENT_NODE => Some(content::DESCRIPTOR),
        VIBRATOR_MANAGER_NODE => Some(VIBRATOR_MANAGER),
        CLIPBOARD_NODE => Some(clipboard::DESCRIPTOR),
        NOTIFICATION_NODE => Some(toast::DESCRIPTOR),
        APP_OPS_NODE => Some(app_ops::DESCRIPTOR),
        JOBS_NODE => Some(jobs::DESCRIPTOR),
        ALARM_NODE => Some(alarm::DESCRIPTOR),
        POWER_NODE => Some(power::DESCRIPTOR),
        DEVICE_IDLE_NODE => Some(power::IDLE_DESCRIPTOR),
        THERMAL_NODE => Some(power::THERMAL_DESCRIPTOR),
        SHORTCUT_NODE => Some(shortcuts::DESCRIPTOR),
        APP_WIDGET_NODE => Some(widgets::DESCRIPTOR),
        URI_GRANTS_NODE => Some(URI_GRANTS),
        LOCALE_NODE => Some(LOCALE),
        ALARM_COMPLETE_NODE => Some(alarm::COMPLETE),
        PERMISSION_MANAGER_NODE => Some(PERMISSION_MANAGER),
        UI_MODE_NODE => Some(UI_MODE),
        PERMISSION_CHECKER_NODE => Some(PERMISSION_CHECKER),
        SPELLING_NODE => Some(spelling::DESCRIPTOR),
        SENSOR_NODE => Some(sensors::DESCRIPTOR),
        MEDIA_SESSION_NODE => Some(media_session::DESCRIPTOR),
        DISCOVERY_NODE => Some(discovery::DESCRIPTOR),
        ACCOUNT_NODE => Some(accounts::DESCRIPTOR),
        WEB_UPDATE_NODE => Some(super::super::activity::authority::WEB_UPDATE_DESCRIPTOR),
        _ if discovery::owns(node) => Some(discovery::CONNECTOR),
        _ if media_session::owns(node) => media_session::descriptor(node),
        _ if node >= FIRST_ABSENT_NODE => absent::descriptor(node),
        _ => None,
    }
}
