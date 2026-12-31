//! Bind the product image and code set before writing package state.
use super::*;

pub fn install_visual(path: &Path) -> io::Result<bool> {
    container::install_with_options(path, container::InstallOptions::default())
}

/// Explicit laboratory operation for the stopped Android volume controls.
/// This lab path is independent of the desktop launcher.
pub fn prepare_stopped(path: &Path) -> io::Result<bool> {
    let bytes = read_source(path)?;
    pending::install(&bytes)
}

/// Prepare native package state for either a disposable launch or a new
/// permanent QuickCore volume. Only the latter records the Settings origin.
pub(super) fn provision_quickcore(
    root: &Path,
    store: &Path,
    lease: &volume::Lease,
    app: AdmittedApp,
    bytes: &[u8],
    logs: LaunchLogs,
) -> io::Result<volume::SettingsTables> {
    with_code(app, bytes, |application, system| {
        // Only an environment gets here with a debug build: see the policy.
        let identity = package_cache::PackageIdentity {
            debuggable: package::app_info::debuggable(&application.inventory().manifest)?,
            ..app.into()
        };
        let staged = package_cache::stage_code(lease, store, app, application)?;
        provision_native(root, store, lease, identity, staged, logs, system)
    })
}

/// The code of an app, all its APKs together, with the image it is for.
pub(super) fn with_code<T>(
    app: AdmittedApp,
    bytes: &[u8],
    use_it: impl FnOnce(Application<'_>, &[ImageApk]) -> io::Result<T>,
) -> io::Result<T> {
    let inventory = package::inspect(bytes).map_err(io::Error::other)?;
    // The same pinned image proves the absent libraries and seals the state.
    let system = system_profile::installation_image()?;
    let libraries = system_profile::resolve_optional_libraries(&inventory.manifest, &system)?;
    let parts = splits::of(app)?;
    let parts: Vec<_> = (parts.iter())
        .map(|part| SplitCode {
            split: part.split,
            bytes: &part.bytes,
            native: &part.native,
        })
        .collect();
    let application = Application::new(&inventory, bytes, libraries)?.with_splits(&parts)?;
    use_it(application, &system)
}

pub(super) fn provision_native(
    root: &Path,
    store: &Path,
    lease: &volume::Lease,
    app: package_cache::PackageIdentity<'_>,
    (application, modified): (Application<'_>, i64),
    logs: LaunchLogs,
    system: &[ImageApk],
) -> io::Result<volume::SettingsTables> {
    let manifest = &application.inventory().manifest;
    with_product(root, manifest, logs, system, |ready| {
        let files = ready.product.files(
            application,
            modified,
            ready.now_ms,
            role_apex::active_names(),
            |name| ready.properties.checked_value(name),
            |requests| lease.initial_data(store, ready.work, requests),
        )?;
        diagnostics::check_installation(ready.work)?;
        package_cache::publish_checked(lease, store, app, &files)?;
        Ok(volume::SettingsTables::fresh())
    })
}

pub(super) fn with_product<T>(
    root: &Path,
    manifest: &package::Manifest,
    logs: LaunchLogs,
    system: &[ImageApk],
    write: impl FnOnce(Ready<'_>) -> io::Result<T>,
) -> io::Result<T> {
    if (system.iter()).any(|p| p.name().eq_ignore_ascii_case(&manifest.package)) {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "pacote da imagem de plataforma",
        ));
    }
    let product = Product {
        system,
        profile: system_profile::packages().ok_or(io::ErrorKind::InvalidData)?,
        rules: system_profile::platform_rules(false)?,
    };
    let (dest, _) = session_path(root)?;
    let _rotation = diagnostics::Rotation(logs == LaunchLogs::Full);
    let scratch = if logs == LaunchLogs::Full {
        println!("evidência de instalação {}", dest.display());
        None
    } else {
        Some(diagnostics::Scratch::new(&dest)?)
    };
    let work = scratch
        .as_ref()
        .map_or(dest.as_path(), |(s, _)| s.work.as_path());
    let result = (|| {
        snapshot::create(work, snapshot::Role::System)?;
        if manifest.has_requested_java_libraries() {
            let session = private_files::open_directory_nofollow(&work.join("session"))?;
            system_profile::check_library_config(&session)?;
        }
        let properties = boot_files::install_properties(work)?;
        let (s, ns) = process::clock_time(process::Clock::Realtime)?;
        write(Ready {
            product,
            now_ms: crate::core::foundation::time::clock_millis(s, ns)?,
            properties: &properties,
            work,
        })
    })();
    if let Some((scratch, mut host)) = scratch {
        if let Err(e) = &result {
            writeln!(host, "quickcore · instalação: {e}")?;
        }
        scratch.finish(&dest, logs, result.is_ok())?;
    }
    result.map_err(|e| io::Error::new(e.kind(), format!("quickcore · instalação: {e}")))
}
