//! Build a worker from the admitted package and its checked installation.
//! Only the subsequent release may commit the pending first use.
use crate::core::constants::android::properties as property_keys;
#[cfg(feature = "counter-audit")]
use crate::core::constants::environment as env_keys;
use super::super::{
    Window, app_components, app_documents, app_languages, app_worker, catalog, visual,
};
use super::{
    AdmittedApp, ComponentUse, Installed, LaunchLogs, SessionControl, SessionSettings, io, package,
    package_cache, system_profile, uptime_millis, visual_request, volume,
};
use crate::android::package::parcel_info::ApplicationInfo;
use crate::platforms::stages::timed_result;

pub(super) fn prepare<'a>(
    app: AdmittedApp,
    bytes: impl std::ops::Deref<Target = [u8]>,
    preverified: Option<package::Outline>,
    logs: LaunchLogs,
    installed: Installed<'a>,
) -> io::Result<(
    app_worker::DirectLaunch<'a>,
    Option<ComponentUse<'a>>,
    SessionControl,
)> {
    let apk = match preverified {
        Some(outline) => outline,
        // The catalog compared the hash of these same bytes with this digest.
        None => package::outline(&bytes, app.digest())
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
        lease,
        owner,
        store,
        hold,
        fresh,
        choices,
        control,
        directory,
        container,
        ..
    } = installed;
    if container {
        visual::authorize_installed(app, &apk.manifest)?;
    }
    let (code, record) = timed_result("quickcore.installed_state", 0, || {
        installed_state(lease, owner, app)
    })
    .map_err(|e| io::Error::new(e.kind(), format!("quickcore · registro da instalação: {e}")))?;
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
    // Only a manifest that asks for a Java library pays for the image scan.
    let libraries = timed_result("quickcore.libraries", 0, || {
        system_profile::resolve_optional_libraries_cached(&apk.manifest)
    })
    .map_err(|e| io::Error::new(e.kind(), format!("quickcore · bibliotecas: {e}")))?;
    let mut manifest = apk.manifest;
    let (kept, save_components) = app_components::prepare(lease, store, owner, app)?;
    manifest.restore_component_states(&kept)?;
    let signing = timed_result("quickcore.signing", 0, || {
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
        install_source: visual::install_source(app.package()),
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
    let (platform, defaults) = super::settings::read_image(|| {
        timed_result(
            "quickcore.platform_manifest",
            0,
            system_profile::permission_source,
        )
    })
    .map_err(|e| io::Error::new(e.kind(), format!("quickcore · framework-res.apk: {e}")))?;
    let mut permissions = platform.registry().map_err(|e| {
        io::Error::new(
            e.kind(),
            format!("quickcore · permissões da plataforma: {e}"),
        )
    })?;
    let low_ram = configuration::low_ram(
        |key| reader.checked_value(key),
        || Ok(reader.get_int(property_keys::DEBUGGABLE)? == Some(1)),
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
            let root = visual::shared_storage(app.package())?;
            let all_files = permissions.all_files(uid);
            io::Result::Ok(app_worker::SharedStorage {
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
    let mut session = timed_result("quickcore.settings", 0, || {
        SessionSettings::prepare_with_defaults(tables, &info, defaults)
    })
    .map_err(|e| {
        io::Error::new(
            e.kind(),
            format!("quickcore · configurações de vínculo: {e}"),
        )
    })?;
    session.provider.1.identify(&owner, app.package());
    // The first global and activity configurations have independent
    // sequences. The only record in this session owns its local identity.
    // A direct ART worker has no -Duser.locale override (libcore System).
    let profile = app_worker::VisualProfile {
        display: if matches!(hold, Window::Interactive(_)) {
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
        .as_deref()
        .unwrap_or(&profile.inherited_locales);
    let languages = timed_result("quickcore.languages", 0, || {
        app_languages::prepare(
            lease,
            store,
            owner,
            app,
            info.locale_config_res,
            (inherited, session.binding.force_rtl),
        )
    })?;
    if let Some(tag) = languages.selected.as_deref() {
        // Restrict the overlay to this process's binding. The settings
        // provider and the host's global locale list remain untouched.
        session.binding.system_locales = Some(configuration::locale_overlay(tag, inherited));
    }
    code.check_path(&lease.root, &installed.state.code_path)?;
    let initial = app_worker::InitialActivity::prepare(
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
    let mut launch = app_worker::DirectLaunch::new(initial, code, lease, owner, data)?;
    launch.languages = Some(languages);
    launch.user_choices = user_choices;
    launch.open_storage = (storage.as_mut())
        .filter(|storage| !storage.all_files && asks_all_files)
        .map(app_worker::SharedStorage::opener)
        .transpose()?;
    launch.storage = storage;
    launch.documents = app_documents::prepare(lease, store, owner, app)?;
    launch.record = hold.record();
    launch.background = hold == Window::Background;
    if container {
        let trace = logs == LaunchLogs::Full;
        let others = visual::neighbors::Neighbors::open(app, directory, trace)
            .map_err(|e| io::Error::new(e.kind(), format!("quickcore · outros apps: {e}")))?;
        launch.others = Some(others);
    }
    Ok((launch, component_use, control))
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
    if [env_keys::APP_SCRIPT, env_keys::COUNTER_CLICKS]
        .iter()
        .any(|v| std::env::var_os(v).is_some())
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
        container.then(|| visual::kept_window_size(app)).flatten(),
        crate::platforms::user_display::main_extent(),
    )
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
