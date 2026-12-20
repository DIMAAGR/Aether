//! AET-169 B4: the execution regime of a hosted session. The composition
//! chooses it once. Subsystems and authorities never see it.
use super::{
    AdmittedApp, LaunchLogs, catalog, package_cache, process, system_profile, visual_request,
    volume, workspace,
};
use crate::android::{
    package::{
        self,
        parcel_info::{ApplicationInfo, ProviderInfo},
    },
    permissions::Permissions,
    settings::{SettingsAuthority, core_settings::BindingSettings},
};
use std::{
    io::{self, Write},
    path::Path,
    time::Duration,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Regime {
    /// The original SystemServer answers every name it publishes today.
    #[default]
    SystemServer,
    /// SystemServer plus responsibilities transferred to Aether authorities.
    Hybrid,
    /// Aether authorities only, without the original SystemServer.
    QuickCore,
}

impl Regime {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "systemserver" => Some(Self::SystemServer),
            "hybrid" => Some(Self::Hybrid),
            "quickcore" => Some(Self::QuickCore),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::SystemServer => "systemserver",
            Self::Hybrid => "hybrid",
            Self::QuickCore => "quickcore",
        }
    }

    /// The managed adapter is itself a SystemServer launcher. Never enter it
    /// for a QuickCore opening, including a disposable APK's provisioning.
    pub(super) fn uses_system_server(self) -> bool {
        matches!(self, Self::SystemServer | Self::Hybrid)
    }

    /// The session manifest: who answers by default, what was transferred,
    /// eliminated or is unavailable. Entries name rows of the AET-169 B2
    /// matrix, so performance results separate less work from missing work.
    pub(super) fn manifest(self) -> String {
        self.manifest_with_offers(&[])
    }

    pub(super) fn manifest_with_offers(self, offers: &[&str]) -> String {
        let (owner, transferred, eliminated, unavailable): (_, &[&str], &[&str], &[&str]) =
            match self {
                Self::SystemServer => ("system_server", &[], &[], &[]),
                // These are existing visual product decisions. No new
                // transfer is claimed before the G11 handoff.
                Self::Hybrid => (
                    "system_server",
                    &[],
                    &["SystemServer.java:network_time_update_service"],
                    &["com.android.server.camera.CameraServiceProxy"],
                ),
                Self::QuickCore => ("quickcore", &[], &[], &[]),
            };
        let list = |items: &[&str]| {
            items
                .iter()
                .map(|item| format!("\"{item}\""))
                .collect::<Vec<_>>()
                .join(",")
        };
        let partial = if self == Self::QuickCore {
            list(&[
                "com.android.server.am.ActivityManagerService",
                "com.android.server.wm.ActivityTaskManagerService",
                "com.android.server.wm.WindowManagerService",
                "com.android.server.display.DisplayManagerService",
                "com.android.server.pm.PackageManagerService",
                "com.android.server.pm.UserManagerService",
            ])
        } else {
            String::new()
        };
        format!(
            "{{\"regime\":\"{}\",\"default_owner\":\"{owner}\",\"transferred\":[{}],\"eliminated\":[{}],\"unavailable\":[{}],\"partial\":[{partial}],\"facade_offers\":[{}],\"matrix\":\"tasks/evidencias/169/matriz-b2.tsv\"}}\n",
            self.name(),
            list(transferred),
            list(eliminated),
            list(unavailable),
            list(offers)
        )
    }
}

pub(super) struct Installed<'a> {
    pub(super) lease: &'a volume::Lease,
    pub(super) owner: [u8; 16],
    pub(super) store: &'a Path,
    pub(super) hold: super::Window<'a>,
}

/// A launch plan is not a first use. Only the authorized release of the
/// visual worker may commit its pending transition.
pub(super) struct ComponentUse<'a> {
    lease: &'a volume::Lease,
    owner: [u8; 16],
    app: AdmittedApp,
    expected: package::app_info::PackageState,
}

impl ComponentUse<'_> {
    pub(super) fn commit(self, store: &Path) -> io::Result<()> {
        self.lease.binding.checked(store)?;
        let code = visual_request::InstalledCode::acquire(&self.lease.root, self.app)?;
        code.check_path(&self.lease.root, &self.expected.code_path)?;
        code.verify_dispatch_target(store, &self.lease.root, &self.owner)?;
        package_cache::component_used(self.lease, self.owner, self.app, &self.expected)
    }
}

/// Start with the admitted package and the platform registry. A reviewed
/// launcher is not a grant to invent an app id or reuse SystemServer state.
pub(super) fn quickcore(
    app: AdmittedApp,
    bytes: &[u8],
    logs: LaunchLogs,
    installed: Option<Installed<'_>>,
) -> io::Result<bool> {
    let apk = package::inspect(bytes)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.message))?;
    catalog::admit(app, &apk).map_err(|item| {
        io::Error::new(io::ErrorKind::PermissionDenied, format!("admissão: {item}"))
    })?;
    let sdk = package::app_info::target_sdk(&apk.manifest)?;
    if matches!(logs, LaunchLogs::Full | LaunchLogs::Terminal) {
        println!(
            "quickcore · pacote {} · launcher {} · target SDK {sdk}",
            app.package(),
            app.launcher()
        );
    }
    let Some(Installed {
        lease,
        owner,
        store,
        hold,
    }) = installed
    else {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "quickcore · instalação temporária aguarda o escritor de pacotes (G6.7). Nenhum processo Android foi iniciado.",
        ));
    };
    let (
        code,
        package::settings::LaunchState {
            package: mut state,
            shell_visible,
        },
    ) = installed_state(lease, owner, app).map_err(|e| {
        io::Error::new(e.kind(), format!("quickcore · registro da instalação: {e}"))
    })?;
    if matches!(logs, LaunchLogs::Full | LaunchLogs::Terminal) {
        println!(
            "quickcore · instalação conferida · UID {} · usuário 0 · stopped={}",
            state.app_id, state.stopped
        );
    }
    // Project one post-use state into both bind and package queries. No
    // guest can receive either until the pending commit has succeeded.
    let component_use = state.stopped.then(|| ComponentUse {
        lease,
        owner,
        app,
        expected: state.clone(),
    });
    state.stopped = false;
    // Same source as guest CLOCK_MONOTONIC in linux::clock. A host
    // presentation timestamp or elapsedRealtimeNanos is not interchangeable.
    let info = package::app_info::application_info(&apk.manifest, &state, 0, uptime_millis()?)
        .map_err(|e| io::Error::new(e.kind(), format!("quickcore · ApplicationInfo: {e}")))?;
    let changes = system_profile::compat_changes(info.target_sdk_version)
        .map_err(|e| io::Error::new(e.kind(), format!("quickcore · compatibilidade: {e}")))?;
    if matches!(logs, LaunchLogs::Full | LaunchLogs::Terminal) {
        println!(
            "quickcore · ApplicationInfo · {} · SDK {} · {} mudanças desativadas · {} para registro",
            info.se_info.as_deref().unwrap_or_default(),
            info.target_sdk_version,
            changes.disabled.len(),
            changes.loggable.len()
        );
    }
    use crate::android::activity::configuration::{self, CompatibilityInfo};
    let reader = system_profile::visual_properties()?;
    let density = CompatibilityInfo::device_density(|key| reader.get_int(key))?;
    let platform = system_profile::platform_manifest()
        .map_err(|e| io::Error::new(e.kind(), format!("quickcore · framework-res.apk: {e}")))?;
    let mut permissions = Permissions::new(&platform).map_err(|e| {
        io::Error::new(
            e.kind(),
            format!("quickcore · permissões da plataforma: {e}"),
        )
    })?;
    let low_ram = configuration::low_ram(
        |key| reader.checked_value(key),
        || Ok(reader.get_int("ro.debuggable")? == Some(1)),
    )?;
    let mut rules = None;
    // Neither a missing feature table nor a failed split lookup is an
    // implicit grant. No runtime grants are persisted by this projection.
    permissions
        .install(
            u32::try_from(info.uid).map_err(|_| io::ErrorKind::InvalidData)?,
            &apk.manifest,
            None,
            || {
                let mut platform = system_profile::platform_rules(low_ram)?;
                let splits = platform.take_splits();
                rules = Some(platform);
                Ok(splits)
            },
        )
        .map_err(|e| io::Error::new(e.kind(), format!("quickcore · permissões do pacote: {e}")))?;
    if matches!(logs, LaunchLogs::Full | LaunchLogs::Terminal) {
        println!(
            "quickcore · permissões preparadas em memória para UID {}",
            info.uid
        );
    }
    // The initial projection is a binding input. Keep Global in its sole
    // authority and release the other read-only tables after projection.
    let tables = lease.settings().map_err(|e| {
        io::Error::new(
            e.kind(),
            format!("quickcore · tabelas de configurações: {e}"),
        )
    })?;
    let session = SessionSettings::prepare(tables, &info).map_err(|e| {
        io::Error::new(
            e.kind(),
            format!("quickcore · configurações de vínculo: {e}"),
        )
    })?;
    // The first global and activity configurations have independent
    // sequences. The only record in this session owns its local identity.
    // A direct ART worker has no -Duser.locale override (libcore System).
    let profile = super::app_worker::VisualProfile {
        display: crate::display::visual_configuration()?,
        inherited_locales: "en-US".into(),
        global_sequence: 1,
        activity_sequence: 1,
        ident: 1,
        device_density: density,
        low_ram,
        shell_visible,
        // Fresh ordinary install, no persisted application override or
        // night-mode power policy in the hosted product.
        night_mode_power_save: false,
        gender: configuration::GrammaticalGender {
            application: 0,
            developer: reader
                .get_int("persist.sys.grammatical_gender")?
                .unwrap_or(0),
        },
    };
    code.check_path(&lease.root, &state.code_path)?;
    let initial = super::app_worker::InitialActivity::prepare(
        profile,
        permissions,
        package::authority::PackageAuthority {
            low_ram,
            packages: vec![package::authority::Installed {
                manifest: apk.manifest,
                state,
            }],
            features: package::authority::FeatureTable::new(Box::new(move || {
                system_profile::features(rules, low_ram)
            })),
            system: system_profile::packages,
            uptime_millis: Box::new(uptime_millis),
        },
        info,
        changes,
        session,
    )
    .map_err(|e| io::Error::new(e.kind(), format!("quickcore · vínculo e lançamento: {e}")))?;
    let mut launch = super::app_worker::DirectLaunch::new(initial, code, lease, owner)?;
    launch.record = hold.record();
    if matches!(logs, LaunchLogs::Full | LaunchLogs::Terminal) {
        launch.log_plan();
    }
    let (dest, _) = super::session_path(&workspace()?)?;
    let trace = logs == LaunchLogs::Full;
    let scratch = if trace {
        println!("evidência {}", dest.display());
        None
    } else {
        Some(super::diagnostics::Scratch::new(&dest)?)
    };
    let work = scratch
        .as_ref()
        .map_or(dest.as_path(), |(s, _)| s.work.as_path());
    use super::binder_domain::direct::{Session, presenter};
    if let Some(r) = hold.record() {
        r.services()?;
    }
    let result = presenter::show(
        launch,
        Session {
            measure: hold.record().is_some(),
            component_use,
            store,
            logs: work,
            trace,
            compositor_timeout: Duration::from_secs(12),
            drain_timeout: Duration::from_secs(12),
        },
        hold,
    )
    .and_then(|()| {
        if let Some(r) = hold.record() {
            r.collect(work, "startup.txt")?;
        }
        lease.binding.checked(store)?;
        super::verify_owner(store, &lease.root, &owner)
    });
    if let Some((scratch, mut host)) = scratch {
        if let Err(e) = &result {
            writeln!(host, "quickcore · {e}")?;
        }
        scratch.finish(&dest, logs, result.is_ok())?;
    }
    result.map(|()| true)
}

/// Prepared together so the process cannot receive another session's
/// table in place of the one used to project its binding.
pub(super) struct SessionSettings {
    pub(super) facades: crate::android::facades::Profile,
    pub(super) binding: BindingSettings,
    pub(super) provider: (ProviderInfo, SettingsAuthority),
}

impl SessionSettings {
    pub(super) fn prepare(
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
        Ok(Self {
            facades: crate::android::facades::Profile::read(
                &tables.secure,
                &settings.global,
                binding.has_soft_input,
            ),
            binding,
            provider: (provider, settings),
        })
    }
}

pub(super) fn uptime_millis() -> io::Result<i64> {
    let (seconds, nanos) = process::clock_time(process::Clock::Monotonic)?;
    clock_millis(seconds, nanos)
}

pub(super) fn clock_millis(seconds: i64, nanos: i64) -> io::Result<i64> {
    if seconds < 0 || !(0..1_000_000_000).contains(&nanos) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    seconds
        .checked_mul(1000)
        .and_then(|s| s.checked_add(nanos / 1_000_000))
        .ok_or(io::ErrorKind::InvalidData.into())
}

fn installed_state(
    lease: &volume::Lease,
    owner: [u8; 16],
    app: AdmittedApp,
) -> io::Result<(
    visual_request::InstalledCode,
    package::settings::LaunchState,
)> {
    let volume = &lease.root;
    let code = visual_request::InstalledCode::acquire(volume, app)?;
    let record = package_cache::installed_state(volume, owner, app)?;
    code.check_path(volume, &record.package.code_path)?;
    Ok((code, record))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_refuse_a_system_identity_before_reading_the_profile() {
        let tables = volume::SettingsTables {
            global: Default::default(),
            system: Default::default(),
            secure: Default::default(),
            config: Default::default(),
        };
        let mut info = crate::android::activity::authority::captured_start()
            .bind
            .info;
        info.uid = 1000;
        assert_eq!(
            SessionSettings::prepare(tables, &info)
                .err()
                .unwrap()
                .kind(),
            io::ErrorKind::PermissionDenied
        );
    }

    #[test]
    fn application_timestamp_truncates_to_guest_uptime_millis() {
        assert_eq!(clock_millis(12, 345_999_999).unwrap(), 12345);
        for (s, n) in [(0, -1), (-1, 0), (0, 1_000_000_000), (i64::MAX, 0)] {
            assert!(clock_millis(s, n).is_err());
        }
    }

    #[test]
    fn names_round_trip_and_quickcore_never_uses_the_managed_adapter() {
        for regime in [Regime::SystemServer, Regime::Hybrid, Regime::QuickCore] {
            assert_eq!(Regime::parse(regime.name()), Some(regime));
        }
        assert_eq!(Regime::parse("SystemServer"), None);
        assert_eq!(Regime::default(), Regime::SystemServer);
        assert!(Regime::SystemServer.uses_system_server());
        assert!(Regime::Hybrid.uses_system_server());
        assert!(!Regime::QuickCore.uses_system_server());
        assert!(
            Regime::Hybrid
                .manifest()
                .contains("network_time_update_service")
        );
        let manifest = Regime::QuickCore.manifest();
        assert!(!manifest.contains("system_server"));
        assert!(manifest.contains(r#""partial":["com.android.server.am.ActivityManagerService""#));
        assert!(manifest.contains(r#""transferred":[]"#));
        assert!(manifest.contains(r#""unavailable":[]"#));
    }

    #[test]
    fn reference_manifest_names_its_owner() {
        let manifest = Regime::SystemServer.manifest();
        assert!(
            manifest
                .starts_with("{\"regime\":\"systemserver\",\"default_owner\":\"system_server\"")
        );
        assert!(manifest.contains("\"transferred\":[]"));
    }
}
