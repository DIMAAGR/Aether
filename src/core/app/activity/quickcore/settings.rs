//! Keep the binding, facade and provider on the same set of settings.
use crate::core::constants::units::NANOS_PER_SECOND;
use super::{io, system_profile, volume};
use crate::android::{
    package::parcel_info::{ApplicationInfo, ProviderInfo},
    settings::{SettingsAuthority, core_settings::BindingSettings},
};
use crate::platforms::process;

/// Prepared together so the process cannot receive another session's
/// table in place of the one used to project its binding.
pub(in super::super) struct SessionSettings {
    pub(in super::super) facades: crate::android::facades::Profile,
    pub(in super::super) binding: BindingSettings,
    pub(in super::super) provider: (ProviderInfo, SettingsAuthority),
}

impl SessionSettings {
    pub(in super::super) fn prepare(
        tables: volume::SettingsTables,
        info: &ApplicationInfo,
    ) -> io::Result<Self> {
        let mut settings = SettingsAuthority::for_application(tables.global, info)?;
        let binding = settings.binding_settings(
            &tables.secure,
            &tables.system,
            &tables.config,
            &system_profile::core_defaults()?,
        )?;
        settings.config = tables.config;
        // This visual profile offers the pinned provider. No Binder call
        // opens its APK, and no generation region is needed to offer it.
        let provider = system_profile::settings_provider(uptime_millis()?)?;
        let facades = crate::android::facades::Profile::read(
            &tables.secure,
            &settings.global,
            &tables.system,
            binding.has_soft_input,
        );
        settings.system = tables.system;
        settings.secure = tables.secure;
        Ok(Self {
            facades,
            binding,
            provider: (provider, settings),
        })
    }
}

pub(in super::super) fn uptime_millis() -> io::Result<i64> {
    let (seconds, nanos) = process::clock_time(process::Clock::Monotonic)?;
    clock_millis(seconds, nanos)
}

pub(in super::super) fn clock_millis(seconds: i64, nanos: i64) -> io::Result<i64> {
    if seconds < 0 || !(0..NANOS_PER_SECOND as i64).contains(&nanos) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    seconds
        .checked_mul(1000)
        .and_then(|s| s.checked_add(nanos / 1_000_000))
        .ok_or(io::ErrorKind::InvalidData.into())
}
