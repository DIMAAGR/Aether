//! The battery and the charger of the host, from the public keys of IOPM.h.
use super::core_foundation::Dictionary;
use std::{
    ffi::{CStr, c_char, c_void},
    io, ptr,
};

// kIOPSNotifyAnyPowerSource
const CHANGED: &CStr = c"com.apple.system.powersources";
// What the driver reports while it has no estimate.
const NO_ESTIMATE: i32 = 0xffff;

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOServiceMatching(class: *const c_char) -> *const c_void;
    fn IOServiceGetMatchingService(port: u32, matching: *const c_void) -> u32;
    fn IORegistryEntryCreateCFProperties(
        entry: u32,
        properties: *mut *const c_void,
        allocator: *const c_void,
        options: u32,
    ) -> i32;
    fn IOObjectRelease(object: u32) -> i32;
}

/// Power as the host sees it now. Absent values are the ones it does not report.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PowerSource {
    /// Whether the host runs from a charger or an outlet.
    pub(crate) external: bool,
    pub(crate) charger: Option<Charger>,
    pub(crate) battery: Option<Battery>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Charger {
    pub(crate) milliamps: i32,
    pub(crate) millivolts: i32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Battery {
    pub(crate) charging: bool,
    pub(crate) full: bool,
    pub(crate) percent: Option<i32>,
    pub(crate) millivolts: Option<i32>,
    /// Positive while it charges.
    pub(crate) milliamps: Option<i32>,
    pub(crate) cycles: Option<i32>,
    pub(crate) minutes_to_full: Option<i32>,
}

impl PowerSource {
    pub(crate) fn read() -> io::Result<Self> {
        // SAFETY: the class name is terminated. The lookup takes over the
        // matching dictionary, and the entry returned is released once.
        let properties = unsafe {
            let matching = IOServiceMatching(c"IOPMPowerSource".as_ptr());
            if matching.is_null() {
                return Err(io::ErrorKind::OutOfMemory.into());
            }
            let entry = IOServiceGetMatchingService(0, matching);
            if entry == 0 {
                return Ok(Self::mains());
            }
            let mut properties = ptr::null();
            let code = IORegistryEntryCreateCFProperties(entry, &mut properties, ptr::null(), 0);
            IOObjectRelease(entry);
            if code != 0 {
                return Err(io::Error::other(format!(
                    "IORegistryEntryCreateCFProperties returned {code:#x}"
                )));
            }
            Dictionary::from_owned(properties).ok_or(io::ErrorKind::InvalidData)?
        };
        Ok(Self::from_properties(&properties))
    }

    /// A host with no battery at all.
    fn mains() -> Self {
        Self {
            external: true,
            ..Self::default()
        }
    }

    fn from_properties(properties: &Dictionary) -> Self {
        let external = properties.boolean(c"ExternalConnected").unwrap_or(false);
        let charger = external
            .then(|| properties.dictionary(c"AdapterDetails"))
            .flatten()
            .and_then(|adapter| {
                Some(Charger {
                    milliamps: adapter.integer(c"Current")?,
                    millivolts: adapter.integer(c"AdapterVoltage")?,
                })
            });
        if !properties.boolean(c"BatteryInstalled").unwrap_or(false) {
            return Self {
                external,
                charger,
                battery: None,
            };
        }
        let charging = properties.boolean(c"IsCharging").unwrap_or(false);
        Self {
            external,
            charger,
            battery: Some(Battery {
                charging,
                full: properties.boolean(c"FullyCharged").unwrap_or(false),
                // Each lookup creates a CF key. Only read the denominator
                // when a numerator exists, including a reported zero.
                percent: properties
                    .integer(c"CurrentCapacity")
                    .and_then(|now| percent(now, properties.integer(c"MaxCapacity")?)),
                millivolts: properties.integer(c"Voltage"),
                milliamps: properties.integer(c"Amperage"),
                cycles: properties.integer(c"CycleCount"),
                minutes_to_full: charging
                    .then(|| properties.integer(c"TimeRemaining"))
                    .flatten()
                    .filter(|minutes| (0..NO_ESTIMATE).contains(minutes)),
            }),
        }
    }
}

fn percent(now: i32, full: i32) -> Option<i32> {
    let percent = i64::from(now)
        .checked_mul(100)?
        .checked_div(i64::from(full))?;
    i32::try_from(percent).ok().map(|value| value.clamp(0, 100))
}

pub(crate) fn watch_power() -> io::Result<super::fd_events::Notification> {
    super::fd_events::Notification::subscribe(CHANGED)
}

#[cfg(feature = "keystore")]
pub(crate) fn live_mode() -> Option<String> {
    let output = crate::platforms::process::sealed("/usr/bin/pmset")
        .args(["-g", "live"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = std::str::from_utf8(&output.stdout).ok()?;
    let modes: Vec<_> = text
        .lines()
        .filter_map(|line| {
            let mut parts = line.split_ascii_whitespace();
            let key = parts.next()?;
            if !matches!(key, "powermode" | "lowpowermode" | "highpowermode") {
                return None;
            }
            Some(format!("{key}={}", parts.next()?.parse::<u32>().ok()?))
        })
        .collect();
    (!modes.is_empty()).then(|| modes.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_host_reports_its_power() {
        let source = PowerSource::read().unwrap();
        let Some(battery) = source.battery else {
            assert!(source.external);
            return;
        };
        assert!(battery.percent.is_some_and(|p| (0..=100).contains(&p)));
        assert!(battery.millivolts.is_some_and(|v| v > 0));
        assert!(!battery.charging || source.external);
        assert!(battery.minutes_to_full.is_none() || battery.charging);
    }

    #[test]
    fn capacities_become_a_percentage() {
        for (now, full, expected) in [
            (99, 100, Some(99)),
            (3115, 3147, Some(98)),
            (101, 100, Some(100)),
            (-1, 100, Some(0)),
            (1, 0, None),
        ] {
            assert_eq!(percent(now, full), expected);
        }
    }

    #[test]
    fn a_change_is_reported_once() {
        unsafe extern "C" {
            fn notify_post(name: *const c_char) -> u32;
        }
        // The real name would wake every program that watches the battery.
        use super::super::fd_events::{Interest, Notification, poll};
        use std::os::fd::AsFd;
        // The name is of the whole Mac: another run of this test posts too.
        let name = format!("dev.aether.test.power-changes.{}", std::process::id());
        let name = std::ffi::CString::new(name).unwrap();
        let changes = Notification::subscribe(&name).unwrap();
        assert_eq!(
            changes.consume().unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
        // SAFETY: the name is terminated.
        assert_eq!(unsafe { notify_post(name.as_ptr()) }, 0);
        let ready = poll(
            &[Interest {
                fd: changes.as_fd(),
                read: true,
                write: false,
            }],
            Some(std::time::Duration::from_secs(5)),
        )
        .unwrap();
        assert!(ready[0].read);
        changes.consume().unwrap();
        assert_eq!(
            changes.consume().unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
    }
}
