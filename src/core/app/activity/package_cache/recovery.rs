//! Decide whether the framework can use the pinned parser cache.
use super::*;

pub(super) fn cold_recovery_needed(
    store: &IntegrityEnvironment,
    recover_restrictions: bool,
) -> io::Result<bool> {
    let [
        (packages, package_reserve, package_backup),
        (restrictions, reserve, backup),
    ] = PACKAGE_REPLICAS;
    store.check_replicas(packages, package_reserve, package_backup, 0o660)?;
    match store.check_replicas(restrictions, reserve, backup, 0o660) {
        Ok(()) => Ok(false),
        Err(_)
            if recover_restrictions
                && store.has_only_backup(restrictions, reserve, backup, 0o660) =>
        {
            Ok(true)
        }
        Err(error) => Err(error),
    }
}

pub(super) fn recovery_launch_state(
    store: &IntegrityEnvironment,
    app: AdmittedApp,
) -> io::Result<settings::LaunchState> {
    settings::package_state(
        &store.read(PACKAGES)?,
        &store.read(PACKAGE_REPLICAS[1].2)?,
        app.package(),
        app.version(),
        app.target_sdk(),
    )
}

pub(super) fn framework_status(
    volume: &File,
    owner: [u8; 16],
    cache: &File,
    recovery_code: Option<&visual_request::InstalledCode>,
) -> io::Result<FrameworkCache> {
    let profiles = crate::platforms::runtime::root().join("target/m05-aosp-profile");
    let product = directory(&profiles.join(PRODUCT))?;
    let (_, _file, version) = apk(&product, "system/framework/framework-res.apk")?;
    let modified = version.modified()?;
    let cached = optional(matches(
        cache,
        "framework-res.apk-16-1571809725",
        "b57495e1b1b14fa2ed1d2635119bf0a8e04aaca42bc732356e5971c17ea3f47a",
        modified,
    ))?;
    if !cached {
        return Ok(FrameworkCache::Regular(0));
    }
    let store = open_store(volume, owner)?;
    if cold_recovery_needed(&store, recovery_code.is_some())? {
        let code = recovery_code.ok_or(INVALID)?;
        let state = recovery_launch_state(&store, code.app())?;
        code.check_path(volume, &state.package.code_path)?;
        return Ok(FrameworkCache::ColdRecovery);
    }
    let time = settings::framework_time(&store.read(PACKAGES)?)?;
    let millis = modified
        .duration_since(UNIX_EPOCH)
        .map_err(|_| INVALID)?
        .as_millis();
    Ok(FrameworkCache::Regular(
        1 + u8::from(time.map(u128::from) == Some(millis)),
    ))
}
