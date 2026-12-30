//! One authenticated ordinary application for a QuickCore invocation.
//! A desktop receipt locates bytes. It cannot supply an Android principal.
use super::*;
use crate::android::{admission::Split, package};
use crate::core::app::admission_check;
use crate::platforms::memory::file::ReadOnlyMap;
use crate::platforms::stages::{timed_bytes, timed_result};
use std::io::ErrorKind;

pub(super) fn authenticate_with_digest(bytes: &[u8], digest: &str) -> io::Result<AdmittedApp> {
    let report = admission_check::preflight_bytes_with_digest(bytes, digest)
        .map_err(|(_, message)| io::Error::other(message))?;
    from_profile(bytes, &report, Vec::new())
}

/// An app that is opening, from the APK that its container holds now. The
/// signature, the manifest and every rule about them are checked each time.
/// The code inside is read again only when these bytes were never examined.
pub(super) fn authenticate_opening(
    bytes: &[u8],
    digest: &str,
    others: Vec<(ReadOnlyMap, String)>,
) -> io::Result<(AdmittedApp, package::Outline)> {
    let (outline, signature) = admission_check::opening_profile(bytes, digest)?;
    let parts = splits::authenticate(&outline.manifest, &signature.signers, others)?;
    let parts = parts.into_iter().map(|part| part.split).collect();
    let app = bind_signed(bytes, &outline, &signature, parts)?;
    Ok((app, outline))
}

pub(super) fn from_profile(
    bytes: &[u8],
    report: &admission_check::Preflight,
    splits: Vec<Split>,
) -> io::Result<AdmittedApp> {
    admission_check::install_profile(report)?;
    bind_signed(bytes, &report.inventory, &report.signature, splits)
}

fn bind_signed(
    bytes: &[u8],
    apk: &impl package::Declares,
    signature: &signature::VerifiedSignature,
    splits: Vec<Split>,
) -> io::Result<AdmittedApp> {
    let (scheme, signer) = package::settings::initial::certificate_metadata(bytes)?;
    if scheme != signature.scheme.installed() || signature.signers.as_slice() != [signer.as_str()] {
        return Err(ErrorKind::PermissionDenied.into());
    }
    bind(apk, signer, splits)
}

fn bind(
    apk: &impl package::Declares,
    signer: String,
    splits: Vec<Split>,
) -> io::Result<AdmittedApp> {
    let app = PendingApp::from_inventory_for(apk, Some(&signer))?;
    let declared_processes =
        package::app_info::declared_processes(apk.manifest()).map_err(io::Error::other)?;
    let id = AdmittedApp::bind_session(
        app.digest,
        signer,
        app.package,
        app.version,
        app.launcher,
        app.target_sdk,
        declared_processes,
        splits,
    )?;
    catalog::admit(id, apk).map_err(io::Error::other)?;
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
    let bytes = timed_result("bind.read", before.len(), || {
        let mut bytes = vec![0; before.len() as usize];
        file.read_exact_at(&mut bytes, 0).map(|()| bytes)
    })?;
    private_files::same_version(&before, &file.metadata()?)?;
    if timed_bytes("bind.hash", before.len(), || sha256_hex(&bytes)) != expected {
        return Err(ErrorKind::PermissionDenied.into());
    }
    // Its own reading of the manifest in the bytes that it just checked. What
    // may run is decided entry by entry, in `admit_package_code` and by ART.
    let outline = timed_result("bind.outline", 0, || package::outline(&bytes, expected))
        .map_err(io::Error::other)?;
    let (_, signer) = timed_result("bind.certificate", 0, || {
        package::settings::initial::certificate_metadata(&bytes)
    })?;
    // The supervisor alone answers for the other APKs. The worker gets their
    // files and admits each one by the digest that comes with it.
    timed_result("bind.identity", 0, || bind(&outline, signer, Vec::new()))?;
    Ok(())
}
