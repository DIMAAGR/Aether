//! Keep public metadata distinct from admission. Construct the application
//! only through the pinned or previously authenticated path.
use super::*;

/// Reconstruct the public certificate metadata of an already bound APK.
/// This parser alone never authenticates a signature.
pub(crate) fn certificate_metadata(
    apk: &[u8],
) -> io::Result<(crate::android::package::signature::Scheme, String)> {
    use crate::android::package::signature::Scheme;
    use crate::shared::{algorithms::digest::sha256_hex, codecs::zip::ZipArchive};
    let zip = ZipArchive::parse(apk).map_err(|_| io::ErrorKind::InvalidData)?;
    let signing = signing::metadata(zip.trailing_data())?;
    let scheme = match signing.scheme {
        2 => Scheme::V2,
        3 => Scheme::V3,
        _ => return Err(io::ErrorKind::Unsupported.into()),
    };
    Ok((scheme, sha256_hex(signing.certificate)))
}

/// The native permission and seinfo profile only represents ordinary apps
/// whose signing identity does not match the installed system packages.
pub(super) fn check_external_certificate<'a>(
    certificate: &[u8],
    mut image_certificates: impl Iterator<Item = &'a [u8]>,
) -> io::Result<()> {
    if image_certificates.any(|known| known == certificate) {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "certificado do aplicativo coincide com pacote da imagem de plataforma",
        ));
    }
    Ok(())
}

/// Single fresh user. Code must be staged under code_path before sealing.
/// The caller supplies the mtime of that file and holds the volume lease.
impl<'a> Application<'a> {
    pub(crate) fn new(
        inventory: &'a crate::android::package::Inventory,
        apk: &'a [u8],
        libraries: Option<AbsentOptionalLibraries>,
    ) -> io::Result<Self> {
        let app =
            AdmittedApp::for_process_digest(&inventory.sha256).ok_or(io::ErrorKind::InvalidData)?;
        if app.package() != inventory.manifest.package
            || inventory.manifest.version_code != Some(app.version())
            || app_info::target_sdk(&inventory.manifest)? != i32::from(app.target_sdk())
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let signing = signing::admitted(apk, app)?;
        Self::with_signing(inventory, apk, signing, libraries)
    }

    pub(crate) fn authenticated(
        inventory: &'a crate::android::package::Inventory,
        apk: &'a [u8],
        verified: &crate::android::package::signature::VerifiedSignature,
        libraries: Option<AbsentOptionalLibraries>,
    ) -> io::Result<Self> {
        if inventory.sha256 != verified.sha256
            || !crate::android::admission::package_name(&inventory.manifest.package)
            || !inventory
                .manifest
                .version_code
                .is_some_and(|version| version > 0)
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let signing = signing::authenticated(apk, verified)?;
        Self::with_signing(inventory, apk, signing, libraries)
    }

    fn with_signing(
        inventory: &'a crate::android::package::Inventory,
        apk: &'a [u8],
        signing: signing::Signing<'a>,
        libraries: Option<AbsentOptionalLibraries>,
    ) -> io::Result<Self> {
        use crate::platforms::process::entropy;
        let mut first = [0; 16];
        let mut second = [0; 16];
        entropy(&mut first)?;
        entropy(&mut second)?;
        let code = app_info::code_path(&inventory.manifest.package, &first, &second);
        Ok(Self {
            inventory,
            apk,
            signing,
            code,
            libraries,
            splits: &[],
        })
    }
}
