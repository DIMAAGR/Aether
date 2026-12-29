//! The lmkd properties this implementation uses. A value set at run time
//! overrides the one of the image.
use crate::android::properties::parse_bool;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Settings {
    /// Priorities to kill from at each pressure level.
    pub(super) medium: i32,
    pub(super) critical: i32,
    pub(super) kill_heaviest: bool,
    /// How long to wait for a process to die before ending another.
    pub(super) kill_timeout: Duration,
    /// Use the memory limits the ActivityManager sent instead of the levels.
    pub(super) use_minfree: bool,
    pub(super) wait_for_boot: bool,
    pub(super) send_statistics: bool,
}

fn integer(value: &str) -> Option<i32> {
    let (negative, digits) = match value.strip_prefix('-') {
        Some(digits) => (true, digits),
        None => (false, value.strip_prefix('+').unwrap_or(value)),
    };
    let (digits, radix) = match digits
        .strip_prefix("0x")
        .or_else(|| digits.strip_prefix("0X"))
    {
        Some(hex) => (hex, 16),
        None if digits.len() > 1 && digits.starts_with('0') => (digits, 8),
        None => (digits, 10),
    };
    // A sign is allowed only once, before the radix prefix. Parsing a
    // bounded unsigned magnitude makes negation safe even for i32::MIN.
    if digits.starts_with(['+', '-']) {
        return None;
    }
    let magnitude = i64::from(u32::from_str_radix(digits, radix).ok()?);
    i32::try_from(if negative { -magnitude } else { magnitude }).ok()
}

impl Settings {
    pub(super) fn load(property: impl Fn(&str) -> Option<String>) -> Self {
        // Each lookup can cross the authority channel. Ask for the image
        // property only if the runtime override is absent or malformed.
        macro_rules! setting {
            ($name:literal, $parse:ident, $default:expr) => {
                property(concat!("persist.device_config.lmkd_native.", $name))
                    .and_then(|v| $parse(&v))
                    .or_else(|| property(concat!("ro.lmk.", $name)).and_then(|v| $parse(&v)))
                    .unwrap_or($default)
            };
        }
        Self {
            medium: setting!("medium", integer, 800),
            critical: setting!("critical", integer, 0),
            kill_heaviest: setting!("kill_heaviest_task", parse_bool, false),
            // Upstream reads a negative time as one that never ends.
            kill_timeout: Duration::from_millis(u64::from(
                setting!("kill_timeout_ms", integer, 100) as u32,
            )),
            use_minfree: setting!("use_minfree_levels", parse_bool, false),
            wait_for_boot: setting!("delay_monitors_until_boot", parse_bool, false),
            send_statistics: property("ro.lmk.log_stats")
                .and_then(|v| parse_bool(&v))
                .unwrap_or(true),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(properties: &[(&str, &str)]) -> Settings {
        Settings::load(|name| {
            properties
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.to_string())
        })
    }

    #[test]
    fn absent_properties_have_the_upstream_defaults() {
        let expected = Settings {
            medium: 800,
            critical: 0,
            kill_heaviest: false,
            kill_timeout: Duration::from_millis(100),
            use_minfree: false,
            wait_for_boot: false,
            send_statistics: true,
        };
        assert_eq!(load(&[]), expected);
        let invalid = [
            ("ro.lmk.medium", ""),
            ("ro.lmk.critical", "1000000000000"),
            ("ro.lmk.kill_heaviest_task", "maybe"),
            ("ro.lmk.kill_timeout_ms", "10ms"),
            ("ro.lmk.log_stats", "2"),
        ];
        assert_eq!(load(&invalid), expected);
    }

    #[test]
    fn a_run_time_value_overrides_the_image() {
        let settings = load(&[
            ("ro.lmk.medium", "700"),
            ("persist.device_config.lmkd_native.medium", "0x384"),
            ("ro.lmk.critical", "-010"),
            ("persist.device_config.lmkd_native.critical", "junk"),
            ("ro.lmk.use_minfree_levels", "y"),
            ("persist.device_config.lmkd_native.kill_heaviest_task", "on"),
            ("ro.lmk.kill_timeout_ms", "0"),
            ("ro.lmk.delay_monitors_until_boot", "true"),
            ("ro.lmk.log_stats", "false"),
        ]);
        assert_eq!((settings.medium, settings.critical), (900, -8));
        assert!(settings.use_minfree && settings.kill_heaviest && settings.wait_for_boot);
        assert_eq!(settings.kill_timeout, Duration::ZERO);
        assert!(!settings.send_statistics);
        let forever = load(&[("ro.lmk.kill_timeout_ms", "-1")]);
        assert!(forever.kill_timeout > Duration::from_secs(86_400));
    }
}
