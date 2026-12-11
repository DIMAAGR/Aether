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

unsafe extern "C" {
    fn notify_register_check(name: *const c_char, token: *mut i32) -> u32;
    fn notify_check(token: i32, changed: *mut i32) -> u32;
    fn notify_cancel(token: i32) -> u32;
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
                percent: properties
                    .integer(c"CurrentCapacity")
                    .zip(properties.integer(c"MaxCapacity"))
                    .and_then(|(now, full)| percent(now, full)),
                millivolts: properties.integer(c"Voltage"),
                milliamps: properties.integer(c"Amperage"),
                cycles: properties.integer(c"CycleCount"),
                minutes_to_full: properties
                    .integer(c"TimeRemaining")
                    .filter(|minutes| charging && (0..NO_ESTIMATE).contains(minutes)),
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

/// Tells when the host last announced a change.
pub(crate) struct PowerChanges(i32);

impl PowerChanges {
    pub(crate) fn watch() -> io::Result<Self> {
        let mut token = 0;
        // SAFETY: the name is terminated and the output is writable.
        match unsafe { notify_register_check(CHANGED.as_ptr(), &mut token) } {
            0 => {
                let changes = Self(token);
                changes.take()?; // The first check always reports a change.
                Ok(changes)
            }
            code => Err(io::Error::other(format!(
                "notify_register_check returned {code}"
            ))),
        }
    }

    /// Whether anything changed since the last time. It reads shared memory.
    pub(crate) fn take(&self) -> io::Result<bool> {
        let mut changed = 0;
        // SAFETY: this owns the token and the output is writable.
        match unsafe { notify_check(self.0, &mut changed) } {
            0 => Ok(changed != 0),
            code => Err(io::Error::other(format!("notify_check returned {code}"))),
        }
    }
}

impl Drop for PowerChanges {
    fn drop(&mut self) {
        // SAFETY: this owns the token and gives it up once.
        unsafe { notify_cancel(self.0) };
    }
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
        let mut token = 0;
        let name = c"dev.aether.test.power-changes";
        // SAFETY: the name is terminated and the output is writable.
        let code = unsafe { notify_register_check(name.as_ptr(), &mut token) };
        assert_eq!(code, 0);
        let changes = PowerChanges(token);
        assert!(changes.take().unwrap());
        assert!(!changes.take().unwrap());
        // SAFETY: the name is terminated.
        assert_eq!(unsafe { notify_post(name.as_ptr()) }, 0);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !changes.take().unwrap() {
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
        assert!(!changes.take().unwrap());
    }
}
