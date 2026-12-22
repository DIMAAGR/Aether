//! Android installation without a launch grant. Uses the existing private
//! volume and committed package-state owner, then publishes a terminal receipt.
use super::installation_identity::{InstallationIdentity, PendingApp};
use super::*;
use crate::android::{admission::package_name, package::settings::initial::Application};
use crate::core::app::admission_check;

const RECEIPT: &[u8] = b"pending-install-v1";
const DENIED: io::ErrorKind = io::ErrorKind::PermissionDenied;

fn read_source_copy(directory: &File, app: &PendingApp) -> io::Result<Vec<u8>> {
    let (bytes, _) =
        private_files::read_object(directory, app.filename().as_bytes(), SOURCE_LIMIT as usize)?;
    if sha256_hex(&bytes) != app.digest {
        return Err(DENIED.into());
    }
    Ok(bytes)
}

/// Even a later compiled row cannot implicitly migrate a pending volume.
pub(super) fn reject_pending(directory: &File) -> io::Result<()> {
    match private_files::entry(directory, RECEIPT) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
        Ok(_) => Err(io::Error::new(DENIED, "admissão de execução pendente")),
    }
}

fn reject_launcher(directory: &File) -> io::Result<()> {
    match private_files::entry(directory, b"launcher-v1") {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
        Ok(_) => Err(DENIED.into()),
    }
}

struct VerifiedInstallation {
    identity: InstallationIdentity,
    stopped: package_cache::StoppedInstallation,
}

fn verify_receipt(
    directory: &File,
    lease: &volume::Lease,
    package: &str,
    receipt: &[u8],
) -> io::Result<VerifiedInstallation> {
    let identity = InstallationIdentity::parse(receipt)?;
    if identity.app.package != package {
        return Err(DENIED.into());
    }
    reject_launcher(directory)?;
    let (bytes, _) = private_files::read_object(
        directory,
        format!("{package}.apk").as_bytes(),
        SOURCE_LIMIT as usize,
    )?;
    let inventory = crate::android::package::inspect(&bytes).map_err(io::Error::other)?;
    let app = PendingApp::from_inventory(&inventory)?;
    let owner = super::identity(directory)?;
    let (scheme, signer) =
        crate::android::package::settings::initial::certificate_metadata(&bytes)?;
    if app.package != package
        || super::identity(&lease.root)? != owner
        || directory.metadata()?.dev() != lease.root.metadata()?.dev()
    {
        return Err(DENIED.into());
    }
    identity.check_installed(&app, &lease.root, owner, scheme, &signer)?;
    let stopped = package_cache::check_pending_state(&lease.root, owner, app.identity())?;
    Ok(VerifiedInstallation { identity, stopped })
}

/// Read only the installed-package directories. No scan of differential
/// sessions, no resolution through the launch catalog, and no Android boot.
pub fn list_pending_apps() -> io::Result<Vec<PendingApp>> {
    let root = workspace()?;
    let directory = package_cache::directory(&root)?;
    let mut result = Vec::new();
    for (name, is_dir) in private_files::entries(&directory)? {
        let Ok(name) = std::str::from_utf8(&name) else {
            continue;
        };
        let Some(package) = name.strip_prefix("installed-") else {
            continue;
        };
        if !is_dir
            || !package_name(package)
            || package.len() > 230
            || admission_check::reserved_install_package(package)
        {
            continue;
        }
        let path = root.join(name);
        let reservation = match reserve(&path) {
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::NotFound
                ) =>
            {
                continue;
            }
            Err(e) => return Err(e),
            Ok(r) => r,
        };
        let pinned = &reservation.0;
        let receipt = match private_files::read_object(pinned, RECEIPT, 1024) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
            Ok((receipt, _)) => receipt,
        };
        let lease = volume::Lease::acquire(pinned, false)?;
        lease.binding.checked(&path.join("volume"))?;
        let app = verify_receipt(pinned, &lease, package, &receipt)?;
        result.push(app.identity.app);
    }
    result.sort_by(|a, b| a.package.cmp(&b.package));
    Ok(result)
}

/// Reauthenticate a committed, stopped package under its existing lease.
/// Verify the immutable Settings origin and prepare the same pure Settings
/// binding projection as QuickCore. No publication or worker follows.
pub fn verify_pending_app(package: &str) -> io::Result<PendingApp> {
    if !package_name(package)
        || package.len() > 230
        || admission_check::reserved_install_package(package)
    {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let root = workspace()?;
    let workspace_dir = package_cache::directory(&root)?;
    let name = format!("installed-{package}");
    let named = private_files::open_directory(&workspace_dir, name.as_bytes())?;
    let dir = root.join(name);
    let reservation = reserve(&dir)?;
    let pinned = &reservation.0;
    if !same_directory(&named.metadata()?, &pinned.metadata()?) {
        return Err(DENIED.into());
    }
    let store = dir.join("volume");
    let lease = volume::Lease::acquire(pinned, false)?;
    lease.binding.checked(&store)?;
    let (receipt, version) = private_files::read_versioned_object(pinned, RECEIPT, 1024)?;
    let installed = verify_receipt(pinned, &lease, package, &receipt)?;
    let bytes = read_source_copy(pinned, &installed.identity.app)?;
    let report = admission_check::preflight_bytes(&bytes)
        .map_err(|(_, message)| io::Error::other(message))?;
    admission_check::install_profile(&report)?;
    let app = PendingApp::from_inventory(&report.inventory)?;
    if app != installed.identity.app {
        return Err(DENIED.into());
    }
    let origin = installed.identity.check_signature(&report.signature)?;
    let check_current = || -> io::Result<VerifiedInstallation> {
        let (current, observed) = private_files::read_versioned_object(pinned, RECEIPT, 1024)?;
        private_files::same_version(&version, &observed)?;
        if current != receipt || read_source_copy(pinned, &app)? != bytes {
            return Err(DENIED.into());
        }
        let current = verify_receipt(pinned, &lease, package, &current)?;
        if current.identity != installed.identity
            || current.stopped.state != installed.stopped.state
        {
            return Err(DENIED.into());
        }
        installed
            .stopped
            .code
            .check_current(&current.stopped.code)?;
        let owner = identity(&lease.root)?;
        verify_owner(&dir, pinned, &owner)?;
        lease.binding.checked(&store)?;
        Ok(current)
    };
    let current = check_current()?;
    let tables = lease.native_fresh_settings(&store, &origin)?;
    let libraries = if report.inventory.manifest.has_requested_java_libraries() {
        let image = system_profile::installation_image()?;
        system_profile::resolve_optional_libraries(&report.inventory.manifest, &image)?
    } else {
        None
    };
    let installed_metadata = crate::android::package::authority::Installed {
        manifest: report.inventory.manifest,
        state: current.stopped.state.package.clone(),
        libraries,
    };
    let now = regime::uptime_millis()?;
    let info = installed_metadata.application_info(0, now)?;
    if installed_metadata
        .package_info(0, now)?
        .application_info
        .as_ref()
        != Some(&info)
    {
        return Err(io::Error::new(DENIED, "inconsistent package metadata"));
    }
    // Exercise the existing Settings binding and coverage without starting
    // a session, registering a URI observer, or publishing a service.
    let settings = regime::SessionSettings::prepare(tables, &info);
    let mut failures =
        super::binding_check::failures(&installed_metadata.manifest, &info, &app.launcher);
    if let Err(e) = settings {
        failures.push(format!("Settings: {e}"));
    }
    check_current()?;
    lease.native_fresh_settings(&store, &origin)?;
    if !failures.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            format!(
                "identidade autenticada, contratos de vínculo QuickCore incompatíveis: {}",
                failures.join("; ")
            ),
        ));
    }
    Ok(app)
}

// Retire only the private staging directory created for this call. Check
// each directory against its named entry before traversing, and unlink
// through pinned descriptors. No path-based recursive deletion can reach
// an existing installed-<package> or follow a link to another volume.
pub(super) fn same_directory(a: &fs::Metadata, b: &fs::Metadata) -> bool {
    a.is_dir() && b.is_dir() && (a.dev(), a.ino(), a.uid()) == (b.dev(), b.ino(), b.uid())
}

pub(super) fn remove_staging(parent: &File, name: &[u8], directory: &File) -> io::Result<()> {
    let before = directory.metadata()?;
    let check_named = || -> io::Result<()> {
        let named = private_files::open_directory(parent, name)?;
        if !same_directory(&before, &named.metadata()?) {
            return Err(DENIED.into());
        }
        Ok(())
    };
    check_named()?;
    for (child, is_directory) in private_files::entries(directory)? {
        check_named()?;
        let entry = private_files::entry(directory, &child)?;
        if entry.metadata.dev() != before.dev() || entry.metadata.uid() != before.uid() {
            return Err(DENIED.into());
        }
        if is_directory {
            let nested = private_files::open_directory(directory, &child)?;
            if !same_directory(&entry.metadata, &nested.metadata()?) {
                return Err(DENIED.into());
            }
            remove_staging(directory, &child, &nested)?;
        } else {
            private_files::remove(directory, &child)?;
        }
    }
    check_named()?;
    private_files::remove_directory(parent, name)
}

/// The only external installation operation. Authenticate first, then create
/// a private stopped package using the native package-state path. The
/// terminal receipt is published after the code, data and owner are bound.
pub(super) fn install(bytes: &[u8]) -> io::Result<bool> {
    let report = admission_check::preflight_bytes(bytes)
        .map_err(|(_, message)| io::Error::other(message))?;
    admission_check::install_profile(&report)?;
    let app = PendingApp::from_inventory(&report.inventory)?;
    let root = workspace()?;
    let workspace_dir = package_cache::directory(&root)?;
    let name = format!("installed-{}", app.package);
    match private_files::entry(&workspace_dir, name.as_bytes()) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => (),
        Err(e) => return Err(e),
        Ok(_) => return Err(io::ErrorKind::AlreadyExists.into()),
    }
    // Resolve against the same pinned image used to write the package state.
    // Reject unsupported declarations before reserving a volume.
    let system = system_profile::installation_image()?;
    let libraries =
        system_profile::resolve_optional_libraries(&report.inventory.manifest, &system)?;
    let application =
        Application::authenticated(&report.inventory, bytes, &report.signature, libraries)?;
    application.extracted_libraries()?;
    // The final install name is only published by an exclusive atomic
    // rename. Until then no listing, resolver or concurrent installer can
    // mistake this staging tree for a committed installation.
    let mut nonce = [0; 16];
    process::entropy(&mut nonce)?;
    let stage = format!("pending-install-{:032x}", u128::from_ne_bytes(nonce));
    private_files::make_directory(&workspace_dir, stage.as_bytes())?;
    let dir = root.join(&stage);
    let reservation = reserve(&dir)?;
    let pinned = &reservation.0;
    if !same_directory(
        &private_files::open_directory(&workspace_dir, stage.as_bytes())?.metadata()?,
        &pinned.metadata()?,
    ) {
        return Err(DENIED.into());
    }
    let mut published = false;
    let result = (|| {
        private_files::publish(pinned, app.filename().as_bytes(), bytes, false)?;
        let source_copy = read_source_copy(pinned, &app)?;
        if source_copy != bytes {
            return Err(DENIED.into());
        }
        let store = dir.join("volume");
        let lease = volume::Lease::acquire(pinned, true)?;
        let staged = package_cache::stage_application(&lease, &store, application)?;
        provision_native(
            &root,
            &store,
            &lease,
            app.identity(),
            staged,
            LaunchLogs::Off,
            &system,
        )?;
        let volume = lease.binding.checked(&store)?;
        let owner = identity(&volume)?;
        if read_source_copy(pinned, &app)? != bytes
            || volume.metadata()?.dev() != pinned.metadata()?.dev()
        {
            return Err(DENIED.into());
        }
        package_cache::check_pending_state(&volume, owner, app.identity())?;
        reject_launcher(pinned)?;
        private_files::publish(pinned, b"identity", &owner, false)?;
        verify_owner(&dir, pinned, &owner)?;
        let identity = InstallationIdentity::new(app.clone(), &volume, owner, &report.signature)?;
        let receipt = identity.record();
        private_files::publish(pinned, RECEIPT, receipt.as_bytes(), false)?;
        let (stored, _) = private_files::read_object(pinned, RECEIPT, 1024)?;
        let reopened = verify_receipt(pinned, &lease, &app.package, &stored)?;
        reopened.identity.check_signature(&report.signature)?;
        if stored != receipt.as_bytes() || reopened.identity != identity {
            return Err(DENIED.into());
        }
        verify_owner(&dir, pinned, &owner)?;
        private_files::rename(
            &workspace_dir,
            stage.as_bytes(),
            &workspace_dir,
            name.as_bytes(),
            false,
        )?;
        published = true;
        let final_dir = root.join(&name);
        verify_owner(&final_dir, pinned, &owner)?;
        lease.binding.checked(&final_dir.join("volume"))?;
        workspace_dir.sync_all()?;
        Ok::<_, io::Error>(())
    })();
    if result.is_err()
        && !published
        && let Err(cleanup) = remove_staging(&workspace_dir, stage.as_bytes(), pinned)
    {
        // Preserve any tree whose identity has changed. Do not try the
        // installed name as a fallback, or remove unrelated contents.
        let error = result.unwrap_err();
        return Err(io::Error::new(
            cleanup.kind(),
            format!("instalação: {error}; reserva preservada {stage}: {cleanup}"),
        ));
    }
    result?;
    println!("{} instalado, admissão de execução pendente", app.package);
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rollback_is_bound_to_the_staging_inode_and_never_follows_links() -> io::Result<()> {
        use std::os::unix::fs::symlink;
        let mut nonce = [0; 16];
        process::entropy(&mut nonce)?;
        let path = std::env::temp_dir().join(format!(
            "aether-pending-rollback-{:032x}",
            u128::from_ne_bytes(nonce)
        ));
        fs::DirBuilder::new().mode(0o700).create(&path)?;
        let result = (|| {
            let root = package_cache::directory(&path)?;
            private_files::make_directory(&root, b"staging")?;
            private_files::make_directory(&root, b"unrelated")?;
            let pinned = private_files::open_directory(&root, b"staging")?;
            let unrelated = private_files::open_directory(&root, b"unrelated")?;
            private_files::publish(&unrelated, b"sentinel", b"untouched", false)?;
            private_files::rename(&root, b"staging", &root, b"original", false)?;
            private_files::rename(&root, b"unrelated", &root, b"staging", false)?;
            assert_eq!(
                remove_staging(&root, b"staging", &pinned)
                    .unwrap_err()
                    .kind(),
                DENIED
            );
            assert_eq!(
                private_files::read_object(&unrelated, b"sentinel", 32)?.0,
                b"untouched"
            );
            private_files::rename(&root, b"staging", &root, b"unrelated", false)?;
            private_files::rename(&root, b"original", &root, b"staging", false)?;
            private_files::make_directory(&pinned, b"nested")?;
            let nested = private_files::open_directory(&pinned, b"nested")?;
            private_files::publish(&nested, b"file", b"remove", false)?;
            symlink(path.join("unrelated"), path.join("staging/link"))?;
            remove_staging(&root, b"staging", &pinned)?;
            assert!(!path.join("staging").exists());
            assert_eq!(
                private_files::read_object(&unrelated, b"sentinel", 32)?.0,
                b"untouched"
            );
            Ok(())
        })();
        fs::remove_dir_all(path)?;
        result
    }

    #[test]
    fn fresh_settings_origin_requires_the_exact_volume_and_no_competing_xml() -> io::Result<()> {
        use std::os::unix::fs::symlink;
        let mut nonce = [0; 16];
        process::entropy(&mut nonce)?;
        let path = std::env::temp_dir().join(format!(
            "aether-fresh-origin-{:032x}",
            u128::from_ne_bytes(nonce)
        ));
        fs::DirBuilder::new().mode(0o700).create(&path)?;
        let result = (|| {
            let parent = package_cache::directory(&path)?;
            let lease = volume::Lease::acquire(&parent, true)?;
            let store = path.join("volume");
            let user_path = store.join("data/system/users/0");
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(&user_path)?;
            let user = user_directory(&lease.root)?;
            private_files::publish(&lease.root, b"identity", &[3; 16], false)?;
            let app = PendingApp {
                package: "org.example.fresh".into(),
                version: 1,
                target_sdk: 35,
                digest: "a".repeat(64),
                launcher: "org.example.fresh.Main".into(),
            };
            let signature = crate::android::package::signature::VerifiedSignature {
                scheme: crate::android::package::signature::Scheme::V3,
                sha256: app.digest.clone(),
                signers: vec!["b".repeat(64)],
                lineage: vec![],
            };
            let proof = InstallationIdentity::new(app.clone(), &lease.root, [3; 16], &signature)?
                .check_signature(&signature)?;
            let wrong_owner = InstallationIdentity::new(app, &lease.root, [4; 16], &signature)?
                .check_signature(&signature)?;
            assert!(lease.settings().is_err());
            lease.native_fresh_settings(&store, &proof)?;
            assert!(lease.native_fresh_settings(&store, &wrong_owner).is_err());
            for name in [
                "settings_global.xml",
                "settings_secure.xml",
                "settings_system.xml",
                "settings_config.xml",
            ] {
                for suffix in ["", ".bak", ".new", ".fallback"] {
                    let entry = format!("{name}{suffix}");
                    private_files::publish(&user, entry.as_bytes(), b"sentinel", false)?;
                    assert!(lease.native_fresh_settings(&store, &proof).is_err());
                    assert_eq!(
                        private_files::read_object(&user, entry.as_bytes(), 32)?.0,
                        b"sentinel"
                    );
                    private_files::remove(&user, entry.as_bytes())?;
                }
            }
            let sentinel = path.join("sentinel");
            fs::write(&sentinel, b"outside")?;
            symlink(&sentinel, user_path.join("settings_global.xml"))?;
            assert!(lease.native_fresh_settings(&store, &proof).is_err());
            assert_eq!(fs::read(&sentinel)?, b"outside");
            private_files::remove(&user, b"settings_global.xml")?;
            lease.native_fresh_settings(&store, &proof)?;
            Ok(())
        })();
        fs::remove_dir_all(path)?;
        result
    }

    #[test]
    fn pending_record_never_grants_an_admitted_launch() -> io::Result<()> {
        let mut nonce = [0; 16];
        process::entropy(&mut nonce)?;
        let path = std::env::temp_dir().join(format!(
            "aether-pending-{:032x}",
            u128::from_ne_bytes(nonce)
        ));
        fs::DirBuilder::new().mode(0o700).create(&path)?;
        let result = (|| {
            let reservation = reserve(&path)?;
            let dir = &reservation.0;
            let lease = volume::Lease::acquire(dir, true)?;
            assert!(reject_pending(dir).is_ok());
            let app = PendingApp {
                package: "org.example.install".into(),
                version: 1,
                target_sdk: 35,
                digest: "a".repeat(64),
                launcher: "org.example.install.Main".into(),
            };
            let signature = crate::android::package::signature::VerifiedSignature {
                scheme: crate::android::package::signature::Scheme::V3,
                sha256: app.digest.clone(),
                signers: vec!["b".repeat(64)],
                lineage: vec![],
            };
            let record =
                InstallationIdentity::new(app.clone(), &lease.root, [3; 16], &signature)?.record();
            assert!(verify_receipt(dir, &lease, "org.other.install", record.as_bytes()).is_err());
            assert!(verify_receipt(dir, &lease, &app.package, record.trim().as_bytes()).is_err());
            assert!(verify_receipt(dir, &lease, &app.package, record.as_bytes()).is_err());
            private_files::publish(dir, RECEIPT, record.as_bytes(), false)?;
            assert_eq!(reject_pending(dir).unwrap_err().kind(), DENIED);
            assert_eq!(AdmittedApp::from_digest(&app.digest), None);
            assert!(named(&app.package).is_none());
            Ok(())
        })();
        fs::remove_dir_all(path)?;
        result
    }
}
