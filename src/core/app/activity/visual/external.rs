//! One authenticated ordinary application for a QuickCore invocation.
//! A desktop receipt locates bytes. It cannot supply an Android principal.
use super::*;
use crate::android::package;
use crate::core::app::admission_check;
use std::io::ErrorKind;

pub(super) fn authenticate_with_digest(bytes: &[u8], digest: &str) -> io::Result<AdmittedApp> {
    authenticate_with_inventory(bytes, digest).map(|(app, _)| app)
}

pub(super) fn authenticate_with_inventory(
    bytes: &[u8],
    digest: &str,
) -> io::Result<(AdmittedApp, package::Inventory)> {
    let report = admission_check::preflight_bytes_with_digest(bytes, digest)
        .map_err(|(_, message)| io::Error::other(message))?;
    let app = from_profile(bytes, &report)?;
    Ok((app, report.inventory))
}

pub(super) fn from_profile(
    bytes: &[u8],
    report: &admission_check::Preflight,
) -> io::Result<AdmittedApp> {
    admission_check::install_profile(report)?;
    let (scheme, signer) = package::settings::initial::certificate_metadata(bytes)?;
    if scheme != report.signature.scheme || report.signature.signers.as_slice() != [signer.as_str()]
    {
        return Err(ErrorKind::PermissionDenied.into());
    }
    bind(&report.inventory, signer)
}

fn bind(inventory: &package::Inventory, signer: String) -> io::Result<AdmittedApp> {
    let app = PendingApp::from_inventory_for(inventory, Some(&signer))?;
    let declared_processes =
        package::app_info::declared_processes(&inventory.manifest).map_err(io::Error::other)?;
    let id = AdmittedApp::bind_session(
        app.digest,
        signer,
        app.package,
        app.version,
        app.launcher,
        app.target_sdk,
        declared_processes,
    )?;
    catalog::admit(id, inventory).map_err(io::Error::other)?;
    Ok(id)
}

pub(super) fn check_regime(app: AdmittedApp, regime: Regime) -> io::Result<()> {
    if app.external() && regime.uses_system_server() {
        return Err(io::Error::new(
            ErrorKind::Unsupported,
            "APK externo requer --regime quickcore neste build",
        ));
    }
    Ok(())
}

/// The supervisor passes a duplicate of the verified code descriptor, never
/// a guest path. The worker reconstructs only its own metadata before ART.
/// Component use, device access and Binder membership remain supervisor-owned.
#[doc(hidden)]
pub fn bind_installed_worker(file: File, expected: &str) -> io::Result<()> {
    use std::os::unix::fs::FileExt;
    let before = file.metadata()?;
    if !before.is_file() || before.nlink() != 1 || before.len() > SOURCE_LIMIT {
        return Err(ErrorKind::InvalidData.into());
    }
    let mut bytes = vec![0; before.len() as usize];
    file.read_exact_at(&mut bytes, 0)?;
    private_files::same_version(&before, &file.metadata()?)?;
    if sha256_hex(&bytes) != expected {
        return Err(ErrorKind::PermissionDenied.into());
    }
    let inventory = package::inspect(&bytes).map_err(io::Error::other)?;
    let (_, signer) = package::settings::initial::certificate_metadata(&bytes)?;
    bind(&inventory, signer)?;
    Ok(())
}
