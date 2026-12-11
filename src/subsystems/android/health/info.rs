//! `HealthInfo`, filled as `BatteryMonitor::updateValues` fills it: what the
//! host does not report keeps the value upstream starts from.
use crate::{platforms::power_source::PowerSource, subsystems::android::binder::wire::Writer};

const STATUS_UNKNOWN: i32 = 1;
const STATUS_CHARGING: i32 = 2;
const STATUS_DISCHARGING: i32 = 3;
const STATUS_NOT_CHARGING: i32 = 4;
const STATUS_FULL: i32 = 5;
const HEALTH_UNKNOWN: i32 = 1;
pub(super) const CHARGING_POLICY_DEFAULT: i32 = 1;
const CAPACITY_LEVEL_UNSUPPORTED: i32 = -1;
const TIME_TO_FULL_UNSUPPORTED: i64 = -1;

/// `BatteryStatus`
pub(super) fn status(source: &PowerSource) -> i32 {
    match &source.battery {
        None => STATUS_UNKNOWN,
        Some(battery) if battery.charging => STATUS_CHARGING,
        Some(_) if !source.external => STATUS_DISCHARGING,
        Some(battery) if battery.full => STATUS_FULL,
        Some(_) => STATUS_NOT_CHARGING,
    }
}

/// `BatteryHealthData` of a battery that tells nothing about its past. The host
/// knows the serial number, which is never the business of the guest.
pub(super) fn write_battery_data(out: &mut Writer) {
    out.parcelable(|fields| {
        fields
            .i64(0) // batteryManufacturingDateSeconds
            .i64(0) // batteryFirstUsageSeconds
            .i64(0) // batteryStateOfHealth
            .i32(-1) // batterySerialNumber: null
            .i32(0); // batteryPartStatus: UNSUPPORTED
    });
}

pub(super) fn write_info(source: &PowerSource, out: &mut Writer) {
    let present = source.battery.is_some();
    let battery = source.battery.clone().unwrap_or_default();
    let charger = source.charger.as_ref();
    let micro = |milli: Option<i32>| milli.unwrap_or(0).saturating_mul(1000);
    out.parcelable(|fields| {
        fields
            .i32(source.external.into()) // chargerAcOnline
            .i32(0) // chargerUsbOnline
            .i32(0) // chargerWirelessOnline
            .i32(0) // chargerDockOnline
            .i32(micro(charger.map(|c| c.milliamps))) // maxChargingCurrentMicroamps
            .i32(micro(charger.map(|c| c.millivolts))) // maxChargingVoltageMicrovolts
            .i32(status(source)) // batteryStatus
            .i32(HEALTH_UNKNOWN) // batteryHealth
            .i32(present.into()) // batteryPresent
            .i32(battery.percent.unwrap_or(0)) // batteryLevel
            .i32(battery.millivolts.unwrap_or(0)) // batteryVoltageMillivolts
            .i32(0) // batteryTemperatureTenthsCelsius
            .i32(micro(battery.milliamps)) // batteryCurrentMicroamps
            .i32(battery.cycles.unwrap_or(0)) // batteryCycleCount
            .i32(0) // batteryFullChargeUah
            .i32(0) // batteryChargeCounterUah
            .string("") // batteryTechnology
            .i32(0) // batteryCurrentAverageMicroamps
            .i32(0) // diskStats
            .i32(0) // storageInfos
            .i32(CAPACITY_LEVEL_UNSUPPORTED)
            .i64(
                battery
                    .minutes_to_full
                    .map_or(TIME_TO_FULL_UNSUPPORTED, |minutes| i64::from(minutes) * 60),
            ) // batteryChargeTimeToFullNowSeconds
            .i32(0) // batteryFullChargeDesignCapacityUah
            .i32(0) // chargingState
            .i32(0) // chargingPolicy
            .i32(0); // batteryHealthData
    });
}
