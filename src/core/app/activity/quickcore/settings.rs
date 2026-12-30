//! Keep the binding, facade and provider on the same set of settings.
use super::{io, system_profile, volume};
use crate::android::{
    package::parcel_info::{ApplicationInfo, ProviderInfo},
    settings::{
        SettingsAuthority,
        core_settings::{BindingSettings, Defaults},
    },
};
use crate::core::constants::units::NANOS_PER_SECOND;
use crate::platforms::{process, stages};

// Only immutable image data crosses the thread boundary. Keep the JAR result
// deferred until its original position in the binding error order.
fn collect_image<M, D>(
    helper: io::Result<std::thread::ScopedJoinHandle<'_, io::Result<D>>>,
    manifest: impl FnOnce() -> io::Result<M>,
) -> io::Result<(M, Option<io::Result<D>>)> {
    let platform = manifest();
    let pending = helper.ok().map(|handle| {
        handle
            .join()
            .unwrap_or_else(|_| Err(io::Error::other("settings image worker panicked")))
    });
    Ok((platform?, pending))
}

fn read_defaults() -> io::Result<Defaults> {
    stages::timed_result("quickcore.core_defaults", 0, system_profile::core_defaults)
}

pub(super) fn read_image<M>(
    manifest: impl FnOnce() -> io::Result<M>,
) -> io::Result<(M, Option<io::Result<Defaults>>)> {
    std::thread::scope(|scope| {
        let link = stages::link();
        let helper = std::thread::Builder::new()
            .name("quickcore-defaults".into())
            .spawn_scoped(scope, move || link.run(read_defaults));
        collect_image(helper, manifest)
    })
}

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
        Self::prepare_with_defaults(tables, info, None)
    }

    pub(super) fn prepare_with_defaults(
        tables: volume::SettingsTables,
        info: &ApplicationInfo,
        pending: Option<io::Result<Defaults>>,
    ) -> io::Result<Self> {
        let mut settings = SettingsAuthority::for_application(tables.global, info)?;
        let binding = settings.binding_settings(
            &tables.secure,
            &tables.system,
            &tables.config,
            &pending.unwrap_or_else(read_defaults)?,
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

#[cfg(test)]
mod overlap_tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn manifest_failure_still_joins_the_helper_and_wins() {
        let finished = AtomicBool::new(false);
        std::thread::scope(|scope| {
            let (release, wait) = std::sync::mpsc::channel();
            let finished_ref = &finished;
            let worker = scope.spawn(move || {
                wait.recv().unwrap();
                finished_ref.store(true, Ordering::Release);
                Err::<(), _>(io::Error::from(io::ErrorKind::InvalidData))
            });
            let result = collect_image(Ok(worker), || {
                release.send(()).unwrap();
                Err::<(), _>(io::Error::from(io::ErrorKind::NotFound))
            });
            assert_eq!(result.unwrap_err().kind(), io::ErrorKind::NotFound);
            assert!(finished.load(Ordering::Acquire));
        });
    }

    #[test]
    fn defaults_failure_is_deferred_until_binding() {
        std::thread::scope(|scope| {
            let worker = scope.spawn(|| Err::<(), _>(io::Error::from(io::ErrorKind::InvalidData)));
            let (manifest, pending) = collect_image(Ok(worker), || Ok(9)).unwrap();
            assert_eq!(manifest, 9);
            assert_eq!(
                pending.unwrap().unwrap_err().kind(),
                io::ErrorKind::InvalidData
            );
        });
    }

    #[test]
    fn missing_thread_keeps_the_serial_read_pending() {
        let unavailable = Err(io::Error::from(io::ErrorKind::WouldBlock));
        let (manifest, pending) = collect_image::<_, ()>(unavailable, || Ok(7)).unwrap();
        assert_eq!(manifest, 7);
        assert!(pending.is_none());
    }
}
