//! Android installation without a launch grant. Uses the existing private
//! volume and committed package-state owner, then publishes a terminal receipt.
use super::installation_identity::{InstallationIdentity, PendingApp};
use super::*;
use crate::android::package::settings::initial::Application;
use crate::core::app::admission_check;
use crate::core::constants::units::KIB;

const RECEIPT_LIMIT: usize = KIB as usize;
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
    if private_files::entry_exists(directory, RECEIPT)? {
        return Err(io::Error::new(DENIED, "admissão de execução pendente"));
    }
    Ok(())
}

fn reject_launcher(directory: &File) -> io::Result<()> {
    if private_files::entry_exists(directory, b"launcher-v1")? {
        return Err(DENIED.into());
    }
    Ok(())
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
    drop(inventory);
    let owner = super::identity(directory)?;
    let (scheme, signer) =
        crate::android::package::settings::initial::certificate_metadata(&bytes)?;
    drop(bytes);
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

fn pending_package(package: &str) -> bool {
    crate::environment::container_package(package)
        && !admission_check::reserved_install_package(package)
}

const INSTALLED_PREFIX: &str = "installed-";

fn pending_directories(directory: &File) -> io::Result<Vec<(Vec<u8>, bool)>> {
    private_files::entries_matching(directory, |name, is_dir| {
        is_dir && name.starts_with(INSTALLED_PREFIX.as_bytes())
    })
}

/// Read only the installed-package directories. No scan of test
/// sessions, no resolution through the launch catalog, and no Android boot.
pub fn list_pending_apps() -> io::Result<Vec<PendingApp>> {
    let root = laboratory();
    let directory = match private_files::open_directory_nofollow(&root) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        directory => directory?,
    };
    let mut result = Vec::new();
    for (name, _) in pending_directories(&directory)? {
        let Ok(name) = std::str::from_utf8(&name) else {
            continue;
        };
        // pending_directories already matched the ASCII prefix on the raw name.
        let package = &name[INSTALLED_PREFIX.len()..];
        if !pending_package(package) {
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
        let receipt = match private_files::read_object(pinned, RECEIPT, RECEIPT_LIMIT) {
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
    if !pending_package(package) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let root = laboratory();
    let workspace_dir = private_files::open_directory_nofollow(&root)?;
    let name = format!("{INSTALLED_PREFIX}{package}");
    let named = private_files::open_directory(&workspace_dir, name.as_bytes())?;
    let dir = root.join(name);
    let reservation = reserve(&dir)?;
    let pinned = &reservation.0;
    if !private_files::same_directory(&named.metadata()?, &pinned.metadata()?) {
        return Err(DENIED.into());
    }
    let store = dir.join("volume");
    let lease = volume::Lease::acquire(pinned, false)?;
    lease.binding.checked(&store)?;
    let (receipt, version) = private_files::read_versioned_object(pinned, RECEIPT, RECEIPT_LIMIT)?;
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
        let (current, observed) =
            private_files::read_versioned_object(pinned, RECEIPT, RECEIPT_LIMIT)?;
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
        // Move only this projection. The verified code stays pinned through
        // the final check against the original installation.
        state: current.stopped.state.package,
        libraries,
        signing: None,
        install_source: Default::default(),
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

/// The only external installation operation. Authenticate first, then create
/// a private stopped package using the native package-state path. The
/// terminal receipt is published after the code, data and owner are bound.
pub(super) fn install(bytes: &[u8]) -> io::Result<bool> {
    let report = admission_check::preflight_bytes(bytes)
        .map_err(|(_, message)| io::Error::other(message))?;
    admission_check::install_profile(&report)?;
    let app = PendingApp::from_inventory(&report.inventory)?;
    let root = laboratory();
    let workspace_dir = private_files::open_directory_nofollow(&root)?;
    let name = format!("{INSTALLED_PREFIX}{}", app.package);
    if private_files::entry_exists(&workspace_dir, name.as_bytes())? {
        return Err(io::ErrorKind::AlreadyExists.into());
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
    let stage = format!("pending-install-{:032x}", container::random()?);
    private_files::make_directory(&workspace_dir, stage.as_bytes())?;
    let dir = root.join(&stage);
    let reservation = reserve(&dir)?;
    let pinned = &reservation.0;
    if !private_files::same_directory(
        &private_files::open_directory(&workspace_dir, stage.as_bytes())?.metadata()?,
        &pinned.metadata()?,
    ) {
        return Err(DENIED.into());
    }
    let mut published = false;
    let result = (|| {
        private_files::publish(pinned, app.filename().as_bytes(), bytes, false)?;
        // Release the comparison buffer before provisioning. The later check
        // must still reopen the source after the volume has been prepared.
        if read_source_copy(pinned, &app)? != bytes {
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
        let (stored, _) = private_files::read_object(pinned, RECEIPT, RECEIPT_LIMIT)?;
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
        && let Err(cleanup) = private_files::remove_tree(&workspace_dir, stage.as_bytes(), pinned)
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

    mod reconstrucao {
        use super::*;

        #[test]
        fn pending_scan_skips_unrelated_entries_before_copy() -> io::Result<()> {
            use std::os::unix::fs::symlink;
            let mut nonce = [0; 16];
            process::entropy(&mut nonce)?;
            let root = std::env::temp_dir().join(format!(
                "aether-pending-scan-{:032x}",
                u128::from_ne_bytes(nonce)
            ));
            fs::DirBuilder::new().mode(0o700).create(&root)?;
            let result = (|| {
                let directory = File::open(&root)?;
                for i in 0..64 {
                    fs::create_dir(root.join(format!("temporary-{i}")))?;
                }
                fs::create_dir(root.join("installed-org.example.app"))?;
                fs::write(root.join("installed-org.example.file"), b"")?;
                symlink(
                    "installed-org.example.app",
                    root.join("installed-org.example.link"),
                )?;
                let selected = pending_directories(&directory)?;
                assert_eq!(selected, [(b"installed-org.example.app".to_vec(), true)]);
                assert!(pending_package("org.example.app"));
                assert!(!pending_package("com.android.systemui"));
                assert!(!pending_package("org..app"));
                assert!(pending_package(&format!("org.{}", "x".repeat(226))));
                assert!(!pending_package(&format!("org.{}", "x".repeat(227))));
                Ok(())
            })();
            fs::remove_dir_all(root)?;
            result
        }
    }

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
            let root = private_files::open_directory_nofollow(&path)?;
            private_files::make_directory(&root, b"staging")?;
            private_files::make_directory(&root, b"unrelated")?;
            let pinned = private_files::open_directory(&root, b"staging")?;
            let unrelated = private_files::open_directory(&root, b"unrelated")?;
            private_files::publish(&unrelated, b"sentinel", b"untouched", false)?;
            private_files::rename(&root, b"staging", &root, b"original", false)?;
            private_files::rename(&root, b"unrelated", &root, b"staging", false)?;
            assert_eq!(
                private_files::remove_tree(&root, b"staging", &pinned)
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
            private_files::remove_tree(&root, b"staging", &pinned)?;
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
            let parent = private_files::open_directory_nofollow(&path)?;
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
