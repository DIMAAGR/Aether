//! Read and commit the verified settings replicas while the lease is held.
use super::*;
use crate::core::constants::android::storage as storage_paths;

/// The bytes that `packages.xml` and its reserve copy agree on.
pub(in super::super) fn package_records(volume: &File, owner: [u8; 16]) -> io::Result<Vec<u8>> {
    verified_store(volume, owner)?.read(PACKAGES)
}

/// From here the records name the next version, and nothing else changes.
pub(in super::super) fn commit_update(
    volume: &File,
    owner: [u8; 16],
    app: AdmittedApp,
    old: &settings::Recorded,
    packages: &[u8],
) -> io::Result<()> {
    let mut store = verified_store(volume, owner)?;
    let users = store.read(RESTRICTIONS)?;
    let before = settings::package_state(
        &store.read(PACKAGES)?,
        &users,
        app.package(),
        old.version,
        old.target_sdk,
    )?;
    let after = settings::package_state(
        packages,
        &users,
        app.package(),
        app.version(),
        app.target_sdk(),
    )?;
    if before.package.app_id != after.package.app_id
        || before.package.code_path == after.package.code_path
        || !after.single_app_image
    {
        return Err(INVALID.into());
    }
    let (name, reserve, backup) = PACKAGE_REPLICAS[0];
    store.replace_replicas(name, reserve, backup, 0o660, packages)
}

pub(in super::super) fn publish_checked(
    lease: &volume::Lease,
    path: &Path,
    app: PackageIdentity<'_>,
    files: &settings::initial::PackageFiles,
) -> io::Result<[u8; 16]> {
    let root = lease.binding.checked(path)?;
    match private_files::open(&root, b"identity", true, false, false) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => (),
        Err(e) => return Err(e),
        Ok(_) => return Err(io::ErrorKind::AlreadyExists.into()),
    }
    package_list::check_build(
        files.list.as_bytes(),
        app.package,
        app.version,
        app.target,
        app.debuggable,
    )?;
    let state = settings::package_state(
        &files.packages,
        &files.restrictions,
        app.package,
        app.version,
        app.target,
    )?;
    verify_stopped_installation(&root, app, &state)?;
    let store = IntegrityEnvironment::create_replicas(
        private_files::open_directory(&root, b"anchor")?,
        private_files::open_directory(&root, b"objects")?,
        &[
            (
                PACKAGES,
                storage_paths::PACKAGE_RESERVE.as_bytes(),
                &files.packages,
            ),
            (
                RESTRICTIONS,
                storage_paths::RESTRICTIONS_RESERVE.as_bytes(),
                &files.restrictions,
            ),
        ],
        0o660,
    )?;
    let owner = store.identity();
    if store.read(PACKAGES)? != files.packages || store.read(RESTRICTIONS)? != files.restrictions {
        return Err(INVALID.into());
    }
    lease.binding.checked(path)?;
    private_files::publish(&root, b"identity", &owner, false)?;
    Ok(owner)
}

/// Reopen a stopped installation through its committed Settings state and
/// original code/data identities. It is not a dispatch grant.
fn verify_stopped_installation(
    root: &File,
    app: PackageIdentity<'_>,
    state: &settings::LaunchState,
) -> io::Result<visual_request::VerifiedPackage> {
    // This single-app product's ordinary UID is the same fixed 10009 as
    // verified by package_list::check before publication and by installd.
    if !state.single_app_image
        || !state.package.stopped
        || state.data.is_none()
        || state.package.first_install_time != state.package.last_update_time
        || state.package.app_id as u32 != app.uid
    {
        return Err(INVALID.into());
    }
    let code = visual_request::VerifiedPackage::acquire(root, app.package, app.digest)?;
    code.check_path(root, &state.package.code_path)?;
    let (ce, de) = code.data_inodes(root, app.package)?;
    if state.data != Some([ce, de]) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(code)
}

pub(in super::super) fn check_pending_state(
    volume: &File,
    owner: [u8; 16],
    app: PackageIdentity<'_>,
) -> io::Result<StoppedInstallation> {
    let state = read_installed_state(volume, owner, app.package, app.version, app.target)?;
    let code = verify_stopped_installation(volume, app, &state)?;
    Ok(StoppedInstallation { state, code })
}

pub(in super::super) fn installed_state(
    volume: &File,
    owner: [u8; 16],
    app: AdmittedApp,
) -> io::Result<settings::LaunchState> {
    read_installed_state(
        volume,
        owner,
        app.package(),
        app.version(),
        app.target_sdk(),
    )
}

/// Of an app that is not the one of this session, whose APK was verified.
pub(in super::super) fn state_of_another(
    volume: &File,
    owner: [u8; 16],
    package: &str,
    version: i64,
    target: i32,
) -> io::Result<settings::LaunchState> {
    read_installed_state(volume, owner, package, version, target)
}

fn read_installed_state(
    volume: &File,
    owner: [u8; 16],
    package: &str,
    version: i64,
    target: impl TryInto<u16>,
) -> io::Result<settings::LaunchState> {
    let store = verified_store(volume, owner)?;
    // Preserve storage errors ahead of an invalid SDK in another package.
    settings::package_state(
        &store.read(PACKAGES)?,
        &store.read(RESTRICTIONS)?,
        package,
        version,
        target.try_into().map_err(|_| io::ErrorKind::InvalidData)?,
    )
}

/// Only the stopped installation needs a second sealed view. The lease
/// is held across dispatch. Do not carry a writable store into the worker.
pub(in super::super) fn component_used(
    lease: &volume::Lease,
    owner: [u8; 16],
    app: AdmittedApp,
    expected: &settings::LaunchState,
) -> io::Result<()> {
    commit_component_use(verified_store(&lease.root, owner)?, app, expected)
}

pub(super) fn commit_component_use(
    mut store: IntegrityEnvironment,
    app: AdmittedApp,
    expected: &settings::LaunchState,
) -> io::Result<()> {
    let users = store.read(RESTRICTIONS)?;
    let system = store.read(PACKAGES)?;
    let read = |bytes: &[u8]| {
        settings::package_state(
            &system,
            bytes,
            app.package(),
            app.version(),
            app.target_sdk(),
        )
    };
    let before = read(&users)?;
    if !expected.package.stopped || &before != expected {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let updated = settings::on_component_use(&users, app.package())?.ok_or(INVALID)?;
    let after = read(&updated)?;
    let mut active = before;
    active.package.stopped = false;
    if after != active {
        return Err(INVALID.into());
    }
    store.replace_replicas(
        RESTRICTIONS,
        storage_paths::RESTRICTIONS_RESERVE.as_bytes(),
        storage_paths::RESTRICTIONS_BACKUP.as_bytes(),
        0o660,
        &updated,
    )
}
