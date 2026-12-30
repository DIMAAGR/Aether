//! `IApplicationThread.bindApplication` (code 5, one-way) as the r1 AIDL
//! proxy writes it. Only the shape an ordinary app start produces is
//! written: only private providers, no instrumentation, profiler, backup,
//! autofill or content capture.

use crate::core::constants::android::parcel::VAL_STRING;

use super::configuration::{CompatibilityInfo, Configuration};
use crate::subsystems::android::{
    binder::{
        Parcel, SharedRegion, TYPE_FD,
        bundle::{self, Reply},
        host_service::push_binder,
        wire::{Binder, Writer},
    },
    package::{
        parcel_info::{ApplicationInfo, ProviderInfo},
        system_config::CompatChanges,
    },
};

use std::{fs::File, io, sync::Arc};

pub(crate) use crate::core::constants::android::interfaces::APPLICATION_THREAD as DESCRIPTOR;
pub(crate) const BIND_APPLICATION: u32 = 5;
use crate::core::constants::android::parcel::VAL_IBINDER;

// The fixed r1 allowlist in ArrayMap wire order, sorted stably by Java
// hash from ActivityManagerService.getCommonServicesLocked insertion order.
// Project only already authorized handles. This never initiates a lookup.
const COMMON: &[&str] = &[
    "permissionmgr",
    "appops",
    "account",
    "graphicsstats",
    "package",
    "window",
    "accessibility",
    "user",
    "alarm",
    "input",
    "mount",
    "power",
    "notification",
    "content",
    "input_method",
    "jobscheduler",
    "vibrator",
    "platform_compat",
    "display",
    "connectivity",
    "network_management",
];

/// Values carried by the r1 coreSettings bundle. Preserve Java string units.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum CoreSetting {
    Integer(i32),
    Float(f32),
    String(Vec<u16>),
}

/// The arguments of `bindApplication` that vary.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BindApplication {
    pub(crate) package_name: String,
    /// `ApplicationInfo` keeps the default one, also in another process.
    pub(crate) process_name: String,
    pub(crate) info: ApplicationInfo,
    /// In the order the process installs and publishes them.
    pub(crate) providers: Vec<ProviderInfo>,
    pub(crate) config: Configuration,
    pub(crate) compat: CompatibilityInfo,
    /// Binder objects already visible to this app, held through delivery by the
    /// composition. Omitted services incur no lookup or acquisition.
    pub(crate) services: Vec<(String, Binder)>,
    pub(crate) core_settings: Vec<(String, CoreSetting)>,
    pub(crate) changes: CompatChanges,
    pub(crate) start_elapsed_millis: i64,
    pub(crate) start_uptime_millis: i64,
}

mod encode;

#[cfg(test)]
pub(super) mod tests;
