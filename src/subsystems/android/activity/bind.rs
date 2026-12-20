//! `IApplicationThread.bindApplication` (code 5, one-way) as the r1 AIDL
//! proxy writes it. Only the shape an ordinary app start produces is
//! written: at most one private provider, no instrumentation, profiler, backup,
//! autofill or content capture.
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

pub(crate) const DESCRIPTOR: &str = "android.app.IApplicationThread";
pub(crate) const BIND_APPLICATION: u32 = 5;
const VAL_STRING: i32 = 0;
const VAL_IBINDER: i32 = 15;
/// `BINDER_TYPE_BINDER`, as `writeStrongBinder(null)` writes it.
const TYPE_BINDER: i32 = 0x7362_2a85;

// ActivityManagerService.getCommonServicesLocked, in r1 insertion order.
// This is a projection of already authorized handles, never a lookup list.
const COMMON: &[&str] = &[
    "package",
    "permissionmgr",
    "window",
    "alarm",
    "display",
    "network_management",
    "connectivity",
    "accessibility",
    "input_method",
    "input",
    "graphicsstats",
    "appops",
    "content",
    "jobscheduler",
    "notification",
    "vibrator",
    "account",
    "power",
    "user",
    "mount",
    "platform_compat",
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
    pub(crate) info: ApplicationInfo,
    pub(crate) provider: Option<Box<ProviderInfo>>,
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

fn long_array(writer: &mut Writer, values: &[i64]) {
    writer.i32(values.len() as i32);
    for value in values {
        writer.i64(*value);
    }
}

fn null_binder(writer: &mut Writer) {
    writer.i32(TYPE_BINDER).i32(0).i64(0).i64(0).i32(0);
}

impl BindApplication {
    fn common_services(&self) -> io::Result<Vec<(&'static str, Binder)>> {
        let mut services = Vec::new();
        for &name in COMMON {
            let mut matches = self.services.iter().filter(|(key, _)| key == name);
            if let Some((_, handle)) = matches.next() {
                if matches!(handle, Binder::Null | Binder::Handle(0) | Binder::Local(0))
                    || matches.next().is_some()
                {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                services.push((name, *handle));
            }
        }
        services.sort_by_key(|(name, _)| bundle::java_hash(name));
        Ok(services)
    }

    pub(crate) fn parcel(&self, fonts: Option<&(Arc<File>, u64)>) -> io::Result<Parcel> {
        let region = fonts
            .map(|(file, size)| SharedRegion::fonts(file, *size))
            .transpose()?;
        let (bytes, offsets) = self.write(region.is_some())?;
        let mut parcel = Parcel::new(bytes, offsets);
        parcel.file = fonts.map(|(file, _)| Arc::clone(file));
        parcel.region = region;
        Ok(parcel)
    }

    fn write(&self, has_fonts: bool) -> io::Result<(Vec<u8>, Vec<u64>)> {
        // No admitted app needs a legacy serial. Never read a host identifier
        // or silently substitute UNKNOWN if a future app needs that contract.
        if self.info.needs_legacy_build_serial() {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "legacy Build.SERIAL",
            ));
        }
        let mut writer = Writer::default();
        let mut offsets = Vec::new();
        writer
            .interface(DESCRIPTOR)
            .string(&self.package_name)
            .i32(1);
        self.info.write_to(&mut writer);
        // No sandbox client. ProviderInfoList.writeTypedList allows
        // squashing, but a single provider cannot repeat an application.
        writer.i32(-1).i32(-1).i32(0).i32(1);
        if let Some(provider) = &self.provider {
            let component = &provider.component;
            if component.application != self.info
                || component.item.package_name != self.info.item.package_name
                || component.process_name != self.info.process_name
                || component.exported
                || !component.enabled
                || component.item.name.is_none()
                || component.item.metadata.is_some()
                || matches!(provider.authority.as_deref(), None | Some("" | "settings"))
            {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            writer.i32(1).i32(1);
            provider.write_to(&mut writer);
        } else {
            writer.i32(-1);
        }
        // testName, profilerInfo, testArguments.
        writer.i32(0).i32(0).i32(0);
        null_binder(&mut writer);
        null_binder(&mut writer);
        // debugMode, enableBinderTracking, trackAllocation,
        // restrictedBackupMode, persistent.
        writer.i32(0).i32(0).i32(0).i32(0).i32(0);
        writer.i32(1);
        self.config.write(&mut writer);
        writer.i32(1);
        self.compat.write(&mut writer);
        let services = self.common_services()?;
        writer.i32(services.len() as i32);
        for (name, handle) in services {
            writer.i32(VAL_STRING).string(name).i32(VAL_IBINDER);
            match handle {
                Binder::Local(node) => push_binder(&mut writer, &mut offsets, node),
                Binder::Handle(id) => writer.handle(&mut offsets, id),
                Binder::Null => return Err(io::ErrorKind::InvalidData.into()),
            }
        }
        writer.i32(1);
        let settings = self
            .core_settings
            .iter()
            .map(|(key, value)| {
                let value = match value {
                    CoreSetting::Integer(value) => Reply::Integer(*value),
                    CoreSetting::Float(value) => Reply::Float(*value),
                    CoreSetting::String(value) => Reply::String(Some(value)),
                };
                (key.as_str(), value)
            })
            .collect();
        bundle::write(&mut writer, settings);
        writer.string("unknown"); // android.os.Build.UNKNOWN
        // autofillOptions, contentCaptureOptions.
        writer.i32(0).i32(0);
        long_array(&mut writer, &self.changes.disabled);
        long_array(&mut writer, &self.changes.loggable);
        if has_fonts {
            writer.i32(1);
            offsets.push(writer.bytes.len() as u64);
            writer.i32(TYPE_FD as i32).i32(0).i64(0).i64(1);
        } else {
            writer.i32(0);
        }
        writer
            .i64(self.start_elapsed_millis)
            .i64(self.start_uptime_millis);
        Ok((writer.bytes, offsets))
    }
}

#[cfg(test)]
pub(super) mod tests;
