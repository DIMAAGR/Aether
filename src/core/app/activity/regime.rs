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
    permissions::{Permissions, decisions::Decisions},
    settings::{SettingsAuthority, core_settings::BindingSettings},
};
use crate::platforms::session_control::SessionControl;
use crate::platforms::stages::{self, timed};
use std::{
    io::{self, Write},
    path::Path,
    time::Duration,
};

const APPSEARCH_MAINTENANCE: &str =
    "android/com.android.server.appsearch.AppSearchMaintenanceService";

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

    pub(super) fn visual_manifest(self, app: AdmittedApp) -> String {
        self.describe(Some(app), &[])
    }

    pub(super) fn manifest_with_offers(self, offers: &[&str]) -> String {
        self.describe(None, offers)
    }

    fn describe(self, visual: Option<AdmittedApp>, offers: &[&str]) -> String {
        const CORE: &[&str] = &[
            "com.android.server.am.ActivityManagerService",
            "com.android.server.wm.ActivityTaskManagerService",
            "com.android.server.wm.WindowManagerService",
            "com.android.server.display.DisplayManagerService",
            "com.android.server.pm.PackageManagerService",
            "com.android.server.pm.UserManagerService",
            "com.android.server.input.InputManagerService",
        ];
        const NETWORK_TIME: &str = "SystemServer.java:network_time_update_service";
        const CAMERA: &str = "com.android.server.camera.CameraServiceProxy";
        const CLASSIFIER: &str =
            "com.android.server.textclassifier.TextClassificationManagerService";
        let owner = if self.uses_system_server() {
            "system_server"
        } else {
            "quickcore"
        };
        let list = |items: &[&str]| {
            items
                .iter()
                .map(|item| format!("\"{item}\""))
                .collect::<Vec<_>>()
                .join(",")
        };
        let mut active = Vec::new();
        let mut unavailable = Vec::new();
        let mut eliminated = Vec::new();
        let mut reasons = Vec::new();
        let mut reference_absent = Vec::new();
        // These are product choices shared with the reference, not new
        // transfers. Runtime publication is measured separately by the broker.
        if let Some(app) = visual.filter(|_| self.uses_system_server()) {
            active.extend_from_slice(CORE);
            active.extend([
                "SystemServer.java:hardware_properties",
                "com.android.server.audio.AudioService",
                "com.android.server.NetworkStatsServiceInitializer",
                "com.android.server.scheduling.RebootReadinessManagerService",
                "com.android.server.appsearch.AppSearchModule",
                "com.android.server.location.altitude.AltitudeService",
                "com.android.server.timedetector.TimeDetectorService",
                "com.android.server.timezonedetector.TimeZoneDetectorService",
            ]);
            // The pinned Android 15 image also lacks this periodic job
            // component. The AppSearch service itself remains active.
            reference_absent.push(APPSEARCH_MAINTENANCE);
            eliminated.push(NETWORK_TIME);
            reasons.push(format!(r#""{NETWORK_TIME}":"macos_clock_discipline""#));
            unavailable.push(CAMERA);
            reasons.push(format!(r#""{CAMERA}":"no_camera_provider""#));
            if crate::android::properties::omit_text_classifier(app) {
                unavailable.push(CLASSIFIER);
                reasons.push(format!(r#""{CLASSIFIER}":"disabled_by_visual_profile""#));
            } else {
                active.push(CLASSIFIER);
            }
        }
        let partial = if self == Self::QuickCore {
            list(CORE)
        } else {
            String::new()
        };
        format!(
            "{{\"regime\":\"{}\",\"default_owner\":\"{owner}\",\"transferred\":[],\"eliminated\":[{}],\"unavailable\":[{}],\"partial\":[{partial}],\"facade_offers\":[{}],\"planned_default_owner\":[{}],\"reference_absent_components\":[{}],\"reasons\":{{{}}},\"matrix\":\"tasks/evidencias/169/matriz-b2.tsv\"}}\n",
            self.name(),
            list(&eliminated),
            list(&unavailable),
            list(offers),
            list(&active),
            list(&reference_absent),
            reasons.join(",")
        )
    }
}

pub(super) struct Installed<'a> {
    #[cfg(feature = "telemetry")]
    pub(super) generation: Option<[u8; 16]>,
    pub(super) fresh: Option<volume::SettingsTables>,
    pub(super) lease: &'a volume::Lease,
    pub(super) owner: [u8; 16],
    pub(super) store: &'a Path,
    pub(super) hold: super::Window<'a>,
    /// What the user answered about the runtime permissions (AET-182).
    pub(super) choices: (Decisions, crate::android::activity::authority::UserChoices),
    pub(super) control: SessionControl,
    /// The directory that this session has locked.
    pub(super) directory: &'a std::fs::File,
    /// The volume of the installed app, not of an environment.
    pub(super) container: bool,
}

/// A launch plan is not a first use. Only the authorized release of the
/// visual worker may commit its pending transition.
pub(super) struct ComponentUse<'a> {
    lease: &'a volume::Lease,
    owner: [u8; 16],
    app: AdmittedApp,
    expected: package::settings::LaunchState,
}

impl ComponentUse<'_> {
    pub(super) fn commit(self, store: &Path) -> io::Result<()> {
        self.lease.binding.checked(store)?;
        let code = visual_request::InstalledCode::acquire(&self.lease.root, self.app)?;
        code.check_path(&self.lease.root, &self.expected.package.code_path)?;
        code.verify_dispatch_target(store, &self.lease.root, &self.owner)?;
        package_cache::component_used(self.lease, self.owner, self.app, &self.expected)
    }
}

/// Start with the admitted package and the platform registry. A reviewed
/// launcher is not a grant to invent an app id or reuse SystemServer state.
pub(super) fn quickcore(
    app: AdmittedApp,
    bytes: impl std::ops::Deref<Target = [u8]>,
    preverified: Option<package::Outline>,
    logs: LaunchLogs,
    installed: Installed<'_>,
) -> io::Result<bool> {
    let apk = match preverified {
        Some(outline) => outline,
        None => package::outline(&bytes, &crate::shared::algorithms::digest::sha256_hex(&bytes))
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.message))?,
    };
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
    let Installed {
        #[cfg(feature = "telemetry")]
        generation,
        lease,
        owner,
        store,
        hold,
        fresh,
        choices,
        control,
        directory,
        container,
    } = installed;
    if container {
        super::visual::authorize_installed(app, &apk.manifest)?;
    }
    let (code, record) = timed("quickcore.installed_state", || installed_state(lease, owner, app)).map_err(|e| {
        io::Error::new(e.kind(), format!("quickcore · registro da instalação: {e}"))
    })?;
    let data = record.data.ok_or(io::ErrorKind::InvalidData)?;
    let component_use = record.package.stopped.then(|| ComponentUse {
        lease,
        owner,
        app,
        expected: record.clone(),
    });
    let shell_visible = record.shell_visible;
    let mut state = record.package;
    if matches!(logs, LaunchLogs::Full | LaunchLogs::Terminal) {
        println!(
            "quickcore · instalação conferida · UID {} · usuário 0 · stopped={}",
            state.app_id, state.stopped
        );
    }
    // Project one post-use state into both bind and package queries. No
    // guest can receive either until the pending commit has succeeded.
    state.stopped = false;
    state.splits = app.splits().to_vec();
    // Same source as guest CLOCK_MONOTONIC in linux::clock. A host
    // presentation timestamp or elapsedRealtimeNanos is not interchangeable.
    let code_path = state.code_path.clone();
    // Only a manifest that asks for a Java library pays for the image scan.
    let libraries = timed("quickcore.libraries", || {
        system_profile::resolve_optional_libraries_cached(&apk.manifest)
    })
        .map_err(|e| io::Error::new(e.kind(), format!("quickcore · bibliotecas: {e}")))?;
    let mut manifest = apk.manifest;
    let (kept, save_components) = super::app_components::prepare(lease, store, owner, app)?;
    manifest.restore_component_states(&kept)?;
    let signing = timed("quickcore.signing", || {
        package::settings::signing_info_with_digest(&bytes, app, app.digest())
    })
        .inspect_err(|e| eprintln!("quickcore · assinatura fora do perfil: {e}"))
        .ok();
    drop(bytes);
    let installed = package::authority::Installed {
        manifest,
        state,
        libraries,
        signing,
        install_source: super::visual::install_source(app.package()),
    };
    let info = installed
        .application_info(0, uptime_millis()?)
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
    let platform = timed("quickcore.platform_manifest", system_profile::platform_manifest)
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
    let uid = u32::try_from(info.uid).map_err(|_| io::ErrorKind::InvalidData)?;
    // Neither a missing feature table nor a failed split lookup is an
    // implicit grant. No runtime grants are persisted by this projection.
    permissions
        .install(uid, &installed.manifest, None, || {
            let mut platform = system_profile::platform_rules(low_ram)?;
            let splits = platform.take_splits();
            rules = Some(platform);
            Ok(splits)
        })
        .map_err(|e| io::Error::new(e.kind(), format!("quickcore · permissões do pacote: {e}")))?;
    let (choices, user_choices) = choices;
    let allowed = permissions.apply(uid, &choices)?;
    let asks_all_files = permissions.may_open_all_files(uid);
    let mut storage = container
        .then(|| {
            let root = super::visual::shared_storage(app.package())?;
            let all_files = permissions.all_files(uid);
            io::Result::Ok(super::app_worker::SharedStorage {
                root,
                all_files,
                later: None,
            })
        })
        .transpose()
        .map_err(|e| io::Error::new(e.kind(), format!("armazenamento compartilhado: {e}")))?;
    if matches!(logs, LaunchLogs::Full | LaunchLogs::Terminal) {
        println!(
            "quickcore · permissões preparadas em memória para UID {uid} · {allowed} de runtime permitidas pelo usuário"
        );
    }
    // The initial projection is a binding input. Keep Global in its sole
    // authority and release the other read-only tables after projection.
    let tables = fresh.map_or_else(|| lease.settings(), Ok).map_err(|e| {
        io::Error::new(
            e.kind(),
            format!("quickcore · tabelas de configurações: {e}"),
        )
    })?;
    let mut session = timed("quickcore.settings", || SessionSettings::prepare(tables, &info)).map_err(|e| {
        io::Error::new(
            e.kind(),
            format!("quickcore · configurações de vínculo: {e}"),
        )
    })?;
    session.provider.1.identify(&owner, app.package());
    // The first global and activity configurations have independent
    // sequences. The only record in this session owns its local identity.
    // A direct ART worker has no -Duser.locale override (libcore System).
    let profile = super::app_worker::VisualProfile {
        display: if matches!(hold, super::Window::Interactive(_)) {
            let start = std::time::Instant::now();
            let points = crate::platforms::user_display::active_extent();
            if matches!(logs, LaunchLogs::Full | LaunchLogs::Terminal) {
                println!(
                    "quickcore · display points={points:?} query_us={}",
                    start.elapsed().as_micros()
                );
            }
            crate::subsystems::android::display::DisplayConfiguration::desktop(
                points,
                crate::display::zoom().unwrap_or(100),
                window_opening(app, container, &installed.manifest, &info, low_ram),
            )?
        } else {
            crate::display::visual_configuration()?
        },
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
    // Languages of the system itself. The provider and the services that
    // r1 runs in system_server never see the application override.
    let inherited = session
        .binding
        .system_locales
        .clone()
        .unwrap_or_else(|| profile.inherited_locales.clone());
    let languages = timed("quickcore.languages", || {
        super::app_languages::prepare(
            lease,
            store,
            owner,
            app,
            info.locale_config_res,
            (&inherited, session.binding.force_rtl),
        )
    })?;
    if let Some(tag) = languages.selected.as_deref() {
        // Restrict the overlay to this process's binding. The settings
        // provider and the host's global locale list remain untouched.
        session.binding.system_locales = Some(configuration::locale_overlay(tag, &inherited));
    }
    code.check_path(&lease.root, &code_path)?;
    let initial = super::app_worker::InitialActivity::prepare(
        profile,
        permissions,
        package::authority::PackageAuthority {
            low_ram,
            single_app_image: record.single_app_image,
            packages: vec![installed],
            requested: Vec::new(),
            can_install_packages: false,
            store: false,
        microg_compat_enabled: std::env::home_dir()
            .is_some_and(|home| package::microg::load_enabled(&home)),
            others: Vec::new(),
            features: package::authority::FeatureTable::new(Box::new(move || {
                system_profile::features(rules, low_ram)
            })),
            system: system_profile::packages,
            uptime_millis: Box::new(uptime_millis),
            save_components,
            ends_app: false,
        },
        info,
        changes,
        session,
    )
    .map_err(|e| io::Error::new(e.kind(), format!("quickcore · vínculo e lançamento: {e}")))?;
    let mut launch = super::app_worker::DirectLaunch::new(initial, code, lease, owner, data)?;
    launch.languages = Some(languages);
    launch.user_choices = user_choices;
    launch.open_storage = (storage.as_mut())
        .filter(|storage| !storage.all_files && asks_all_files)
        .map(super::app_worker::SharedStorage::opener)
        .transpose()?;
    launch.storage = storage;
    launch.documents = super::app_documents::prepare(lease, store, owner, app)?;
    launch.record = hold.record();
    launch.background = hold == super::Window::Background;
    if container {
        let trace = logs == LaunchLogs::Full;
        let others = super::visual::neighbors::Neighbors::open(app, directory, trace)
            .map_err(|e| io::Error::new(e.kind(), format!("quickcore · outros apps: {e}")))?;
        launch.others = Some(others);
    }
    if matches!(logs, LaunchLogs::Full | LaunchLogs::Terminal) {
        launch.log_plan();
    }
    stages::mark("quickcore.planned");
    let root = workspace()?;
    #[cfg(feature = "telemetry")]
    let (dest, _) = match generation {
        Some(id) => super::session_destination(&root, id),
        None => super::session_path(&root)?,
    };
    #[cfg(not(feature = "telemetry"))]
    let (dest, _) = super::session_path(&root)?;
    let trace = logs == LaunchLogs::Full;
    let _rotation = super::diagnostics::Rotation(trace);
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
    let session = Session {
        measure: hold.record().is_some(),
        component_use,
        store,
        logs: work,
        trace,
        compositor_timeout: Duration::from_secs(12),
        drain_timeout: Duration::from_secs(12),
    };
    let result = match hold {
        super::Window::Background => presenter::attend(launch, session, control),
        _ => presenter::show(launch, session, hold, control),
    };
    // show has joined the scoped broker and presenter and dropped all
    // worker guards, including on error. Only now may the suite move logs.
    if trace && work.is_dir() {
        // A staging failure can precede creation of the activation stream.
        if result.is_err() && !work.join("activation.jsonl").try_exists()? {
            super::binder_domain::log(work, "activation.jsonl")?;
        }
        super::binder_domain::child_sample::mark(work, "session.core.collected")?;
    }
    let result = result.and_then(|()| {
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

/// Where the window of this session starts, in points.
fn window_opening(
    app: AdmittedApp,
    container: bool,
    manifest: &package::Manifest,
    info: &ApplicationInfo,
    low_ram: bool,
) -> [u32; 2] {
    // The scripts of the laboratory name the points of this window.
    #[cfg(feature = "counter-audit")]
    if ["AETHER_APP_SCRIPT", "AETHER_COUNTER_CLICKS"].iter().any(|v| std::env::var_os(v).is_some())
        && std::env::var_os("AETHER_AUDIT_OPENING").is_none()
    {
        return [300, 667];
    }
    let orientation = crate::android::package::app_info::launcher_info(manifest, info, low_ram)
        .map_or(-1, |activity| activity.screen_orientation);
    crate::display::opening(
        crate::display::window_shape().unwrap_or_else(|error| {
            eprintln!("formato da janela ilegível, usa o padrão: {error}");
            Default::default()
        }),
        orientation,
        container.then(|| super::visual::kept_window_size(app)).flatten(),
        crate::platforms::user_display::main_extent(),
    )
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
                .visual_manifest(crate::android::visual_fixture::VisualFixture::Counter.app())
                .contains("network_time_update_service")
        );
        let manifest = Regime::QuickCore.manifest();
        assert!(!manifest.contains("system_server"));
        assert!(manifest.contains(r#""partial":["com.android.server.am.ActivityManagerService""#));
        assert!(manifest.contains(r#""transferred":[]"#));
        assert!(manifest.contains(r#""unavailable":[]"#));
    }

    #[test]
    fn managed_visual_owners_follow_product_and_match_b2() {
        use crate::android::visual_fixture::VisualFixture;
        let matrix = include_str!("../../../../tasks/evidencias/169/matriz-b2.tsv");
        let names: std::collections::BTreeSet<_> = matrix
            .lines()
            .filter_map(|line| line.split_once('\t').map(|(name, _)| name))
            .collect();
        for app in AdmittedApp::all() {
            let hybrid = Regime::Hybrid.visual_manifest(app);
            let reference = Regime::SystemServer.visual_manifest(app);
            assert_eq!(hybrid.replacen("hybrid", "systemserver", 1), reference);
            let mut seen = std::collections::BTreeSet::new();
            let entries = |key: &str| {
                hybrid
                    .split_once(&format!(r#""{key}":["#))
                    .unwrap()
                    .1
                    .split_once(']')
                    .unwrap()
                    .0
            };
            for key in ["planned_default_owner", "unavailable", "eliminated"] {
                for name in entries(key).split(',').map(|s| s.trim_matches('"')) {
                    assert!(names.contains(name) && seen.insert(name), "{name}");
                }
            }
            assert_eq!(seen.len(), 18);
            for component in [
                "com.android.server.audio.AudioService",
                "com.android.server.NetworkStatsServiceInitializer",
                "com.android.server.scheduling.RebootReadinessManagerService",
                "com.android.server.appsearch.AppSearchModule",
            ] {
                assert!(entries("planned_default_owner").contains(component));
                assert!(!Regime::QuickCore.visual_manifest(app).contains(component));
            }
            assert!(
                entries("planned_default_owner")
                    .contains("com.android.server.location.altitude.AltitudeService")
            );
            assert!(
                entries("planned_default_owner").contains("SystemServer.java:hardware_properties")
            );
            assert!(
                entries("planned_default_owner")
                    .contains("com.android.server.input.InputManagerService")
            );
            assert!(entries("planned_default_owner").contains("TimeDetectorService"));
            assert!(entries("eliminated").contains("network_time_update_service"));
            assert!(entries("unavailable").contains("CameraServiceProxy"));
            assert!(entries("transferred").is_empty());
            assert_eq!(
                entries("reference_absent_components"),
                format!("\"{APPSEARCH_MAINTENANCE}\"")
            );
            assert!(
                !Regime::QuickCore
                    .visual_manifest(app)
                    .contains(APPSEARCH_MAINTENANCE)
            );
            let omitted = entries("unavailable").contains("TextClassificationManagerService");
            if app.fixture() == Some(VisualFixture::Counter) {
                assert!(omitted);
            }
            if app.fixture().is_none() || app.fixture() == Some(VisualFixture::Input) {
                assert!(!omitted);
            }
        }
        assert!(
            !Regime::SystemServer
                .manifest()
                .contains("TextClassificationManagerService")
        );
        assert!(
            !Regime::SystemServer
                .manifest()
                .contains(APPSEARCH_MAINTENANCE)
        );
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
