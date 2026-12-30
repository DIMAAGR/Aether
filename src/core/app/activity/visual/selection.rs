//! Resolve aliases, bound source reads and classify stopped installations.
use super::*;
use crate::core::constants::session as session_files;
use crate::core::constants::units::MIB;

pub(super) fn named(target: &str) -> Option<AdmittedApp> {
    AdmittedApp::all()
        .find(|app| target == app.package() || target.eq_ignore_ascii_case(app.stem()))
}

pub(super) fn has_container(app: AdmittedApp) -> io::Result<bool> {
    match container::path(app)?.symlink_metadata() {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

pub(super) fn has_selection(target: &str) -> io::Result<bool> {
    if named(target).is_some() {
        return Ok(true);
    }
    let path = Path::new(target);
    if !path.try_exists()? && container::has_external_by_name(target)? {
        return Ok(true);
    }
    Ok(path.extension().is_some_and(|ext| ext == "aet"))
}

/// The app, and its authenticated bytes when the name itself required them.
pub(super) type Selected = (AdmittedApp, Option<(ApkBytes, package::Outline)>);

pub(super) fn selection_with_data(target: &str) -> io::Result<Option<Selected>> {
    if let Some(app) = named(target) {
        return Ok(Some((app, None)));
    }
    let path = Path::new(target);
    if !path.try_exists()? {
        if let Some((app, map, inventory)) = container::external_by_name_with_data(target)? {
            return Ok(Some((app, Some((ApkBytes::Mapped(map), inventory)))));
        }
    }
    if path.extension().is_some_and(|ext| ext == "aet") {
        return container::from_path(path).map(|app| Some((app, None)));
    }
    Ok(None)
}

pub(super) fn selection(target: &str) -> io::Result<Option<AdmittedApp>> {
    selection_with_data(target).map(|opt| opt.map(|(app, _)| app))
}

pub(in crate::core::app) use crate::core::constants::android::apk::MAX_APK_SIZE as SOURCE_LIMIT;

pub(in crate::core::app) fn read_source(path: &Path) -> io::Result<Vec<u8>> {
    read_bounded(path, SOURCE_LIMIT)
}

fn read_bounded(path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    if !path.symlink_metadata()?.is_file() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let file = File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.len() > limit {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("esperado arquivo regular até {} MiB", limit / MIB),
        ));
    }
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(bytes)
}

/// `digest` is the SHA-256 that the caller took from these same bytes. The app
/// that comes back has it too.
pub(super) fn admitted(bytes: &[u8], digest: &str) -> io::Result<AdmittedApp> {
    match AdmittedApp::from_digest(digest) {
        Some(app) => Ok(app),
        None => external::authenticate_with_digest(bytes, digest),
    }
}

pub(super) fn installed(app: AdmittedApp) -> io::Result<PathBuf> {
    // Resolve the bundle root at entry, but name a laboratory installation
    // only when the container and the audit guard allow that fallback.
    let legacy_root = laboratory();
    let place = container::path(app)?;
    let runtime = place.join("runtime");
    if app.external() || installation(&runtime)? != Installation::Absent || kept(&place)? {
        container::checked_directory(app)?;
        return Ok(runtime);
    }
    // A test under another HOME never opens the volume of this checkout.
    #[cfg(feature = "counter-audit")]
    if std::env::var_os("AETHER_AUDIT_OWN_VOLUME").is_some() {
        return Ok(runtime);
    }
    let legacy = legacy_root.join(format!("installed-{}", app.package()));
    if installation(&legacy)? != Installation::Absent {
        return Ok(legacy);
    }
    Ok(runtime)
}

/// The data of the app outlives `runtime`, which is rebuilt from the APK.
/// Containers prepared before AET-076 keep both in `runtime`.
pub(super) fn kept(place: &Path) -> io::Result<bool> {
    match place.join(session_files::VOLUME_DIR).symlink_metadata() {
        Ok(m) => Ok(m.is_dir()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

pub(super) fn installation(dir: &Path) -> io::Result<Installation> {
    let absent = |e: &io::Error| e.kind() == io::ErrorKind::NotFound;
    match dir.symlink_metadata() {
        Err(e) if absent(&e) => return Ok(Installation::Absent),
        Err(e) => return Err(e),
        Ok(m) if !m.is_dir() => return Ok(Installation::Incomplete),
        Ok(_) => {}
    }
    match dir.join("launcher-v1").symlink_metadata() {
        Ok(m) if m.is_file() => Ok(Installation::Installed),
        Ok(_) => Ok(Installation::Incomplete),
        Err(e) if absent(&e) => Ok(Installation::Incomplete),
        Err(e) => Err(e),
    }
}

/// Like `installation`, where the record of another version is not one.
pub(super) fn installation_of(app: AdmittedApp, dir: &Path) -> io::Result<Installation> {
    let state = installation(dir)?;
    if state == Installation::Installed && app.external() && !catalog::names(dir, app)? {
        return Ok(Installation::Incomplete);
    }
    Ok(state)
}

/// Whether a WebView is installed. The session checks its code before use.
pub(in super::super) fn web_installed() -> bool {
    container::base_file(crate::android::web::provider::PACKAGE).is_ok()
}

/// Registry lookup only. Absence is not a rejection by the stopped installer.
pub fn check_visual_source(path: &Path) -> io::Result<&'static str> {
    let bytes = read_source(path)?;
    AdmittedApp::from_digest(&sha256_hex(&bytes))
        .map(AdmittedApp::package)
        .ok_or_else(|| io::Error::new(
            io::ErrorKind::InvalidInput,
            "APK sem linha revisada no registro de admissão (AET-062). --check consulta apenas o registro de execução. Use aether install --preflight <apk> para autenticar o perfil e aether install <apk> para tentar a instalação inativa, sem concessão de execução.",
        ))
}
