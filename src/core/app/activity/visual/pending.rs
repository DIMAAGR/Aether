//! Android installation without a launch grant. Uses the existing private
//! volume and committed package-state owner, then publishes a terminal receipt.
use super::*;
use crate::android::{
    admission::{class_name, package_name},
    package::settings::initial::Application,
};
use crate::core::app::admission_check;

const RECEIPT: &[u8] = b"pending-install-v1";
const INVALID: io::ErrorKind = io::ErrorKind::InvalidData;
const DENIED: io::ErrorKind = io::ErrorKind::PermissionDenied;

/// A committed external package, still awaiting admission to a session.
/// Values from this list projection cannot construct an AdmittedApp.
#[derive(Debug, PartialEq, Eq)]
pub struct PendingApp {
    pub package: String,
    pub version: i64,
    pub target_sdk: u16,
    pub digest: String,
    pub launcher: String,
}

impl PendingApp {
    fn identity(&self) -> package_cache::PackageIdentity<'_> {
        package_cache::PackageIdentity {
            package: &self.package,
            digest: &self.digest,
            version: self.version,
            target: self.target_sdk,
            uid: 10009,
        }
    }

    fn inventory(inventory: &crate::android::package::Inventory) -> io::Result<Self> {
        let manifest = &inventory.manifest;
        let app = Self {
            package: manifest.package.clone(),
            version: manifest.version_code.ok_or(INVALID)?,
            target_sdk: manifest
                .target_sdk
                .as_ref()
                .ok_or(INVALID)?
                .parse()
                .map_err(|_| INVALID)?,
            digest: inventory.sha256.clone(),
            launcher: catalog::visual_profile(inventory)
                .map_err(io::Error::other)?
                .to_owned(),
        };
        if !package_name(&app.package)
            || app.package.len() > 230
            || !class_name(&app.launcher)
            || app.version <= 0
            || !(28..=crate::android::admission::MAX_TARGET_SDK).contains(&app.target_sdk)
            || admission_check::reserved_install_package(&app.package)
        {
            return Err(DENIED.into());
        }
        Ok(app)
    }

    fn filename(&self) -> String {
        format!("{}.apk", self.package)
    }

    fn record(&self, volume: &File, owner: [u8; 16], signer: &str) -> io::Result<String> {
        Ok(format!(
            "AETP1 {:032x} {} {} {} {} {} {} {} {} {}\n",
            u128::from_be_bytes(owner),
            volume.metadata()?.ino(),
            self.digest,
            signer,
            self.package,
            self.version,
            self.target_sdk,
            self.launcher,
            package_cache::SYSTEM,
            package_cache::PRODUCT,
        ))
    }
}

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

fn verify_receipt(
    directory: &File,
    lease: &volume::Lease,
    package: &str,
    receipt: &[u8],
) -> io::Result<PendingApp> {
    let text = std::str::from_utf8(receipt).map_err(|_| INVALID)?;
    let fields: Vec<_> = text.strip_suffix('\n').ok_or(INVALID)?.split(' ').collect();
    let ["AETP1", _, _, _, signer, stored_package, _, _, _, _, _] = fields.as_slice() else {
        return Err(INVALID.into());
    };
    if stored_package != &package
        || signer.len() != 64
        || !signer
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    {
        return Err(INVALID.into());
    }
    reject_launcher(directory)?;
    let (bytes, _) = private_files::read_object(
        directory,
        format!("{package}.apk").as_bytes(),
        SOURCE_LIMIT as usize,
    )?;
    let inventory = crate::android::package::inspect(&bytes).map_err(io::Error::other)?;
    let app = PendingApp::inventory(&inventory)?;
    let owner = identity(directory)?;
    if app.package != package
        || crate::android::package::settings::initial::certificate_digest(&bytes)? != *signer
        || identity(&lease.root)? != owner
        || directory.metadata()?.dev() != lease.root.metadata()?.dev()
        || app.record(&lease.root, owner, signer)?.as_bytes() != receipt
    {
        return Err(DENIED.into());
    }
    package_cache::check_pending_state(&lease.root, owner, app.identity())?;
    Ok(app)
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
        result.push(app);
    }
    result.sort_by(|a, b| a.package.cmp(&b.package));
    Ok(result)
}

// Retire only the private staging directory created for this call. Check
// each directory against its named entry before traversing, and unlink
// through pinned descriptors. No path-based recursive deletion can reach
// an existing installed-<package> or follow a link to another volume.
fn same_directory(a: &fs::Metadata, b: &fs::Metadata) -> bool {
    a.is_dir() && b.is_dir() && (a.dev(), a.ino(), a.uid()) == (b.dev(), b.ino(), b.uid())
}

fn remove_staging(parent: &File, name: &[u8], directory: &File) -> io::Result<()> {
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
    let app = PendingApp::inventory(&report.inventory)?;
    let signer = report.signature.signers.first().ok_or(INVALID)?;
    // Reject representations the Settings writer cannot serialize before
    // reserving a volume (including v3.1 and rotation).
    let application = Application::authenticated(&report.inventory, bytes, &report.signature)?;
    application.direct_libraries()?;
    let root = workspace()?;
    let workspace_dir = package_cache::directory(&root)?;
    let name = format!("installed-{}", app.package);
    match private_files::entry(&workspace_dir, name.as_bytes()) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => (),
        Err(e) => return Err(e),
        Ok(_) => return Err(io::ErrorKind::AlreadyExists.into()),
    }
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
        let receipt = app.record(&volume, owner, signer)?;
        private_files::publish(pinned, RECEIPT, receipt.as_bytes(), false)?;
        let (stored, _) = private_files::read_object(pinned, RECEIPT, 1024)?;
        if stored != receipt.as_bytes()
            || verify_receipt(pinned, &lease, &app.package, &stored)? != app
        {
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
            let signer = "b".repeat(64);
            let record = app.record(&lease.root, [3; 16], &signer)?;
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
