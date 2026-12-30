//! Bind the public metadata to the admitted or just verified application.
//! The serializer receives only the result of the original checks.
use crate::core::constants::units::MIB;
use super::*;

impl Signing<'_> {
    fn info(&self) -> SigningInfo {
        SigningInfo {
            scheme: self.scheme,
            certificate: self.certificate.to_vec(),
            past: (self.past.iter()).map(|(cert, may)| (cert.to_vec(), *may)).collect(),
        }
    }

    /// Whether apksig, which checked the signatures, read the same.
    fn check(&self, verified: &VerifiedSignature) -> io::Result<()> {
        let scheme = match verified.scheme {
            Scheme::V2 => 2,
            // Android keeps no separate version for the block of v3.1.
            Scheme::V3 | Scheme::V31 => 3,
        };
        let past = (self.past.iter()).map(|(cert, may)| (sha256_hex(cert), *may as u32));
        if self.scheme != scheme
            || verified.signers != [sha256_hex(self.certificate)]
            || !past.eq(verified.lineage.iter().cloned())
        {
            return Err(PermissionDenied.into());
        }
        Ok(())
    }
}

pub(in super::super) fn admitted(apk: &[u8], app: AdmittedApp) -> io::Result<Signing<'_>> {
    admitted_with_digest(apk, app, &sha256_hex(apk))
}

fn admitted_with_digest<'a>(
    apk: &'a [u8],
    app: AdmittedApp,
    digest: &str,
) -> io::Result<Signing<'a>> {
    if apk.len() as u64 > MAX_APK_SIZE || digest != app.digest() {
        return Err(PermissionDenied.into());
    }
    let zip = ZipArchive::parse(apk).map_err(|_| InvalidData)?;
    let signing = metadata(zip.trailing_data())?;
    if sha256_hex(signing.certificate) != app.signer() {
        return Err(PermissionDenied.into());
    }
    Ok(signing)
}

/// The certificate `PackageInfo` shows, of an APK that admission pinned,
/// reusing a SHA-256 hex digest computed over the exact same immutable `apk`.
pub(crate) fn signing_info_with_digest(
    apk: &[u8],
    app: AdmittedApp,
    digest: &str,
) -> io::Result<SigningInfo> {
    let signing = admitted_with_digest(apk, app, digest)?;
    Ok(signing.info())
}

/// The same, of the platform APK, which the caller checked against its pin.
pub(crate) fn platform_signing_info(apk: &[u8]) -> io::Result<SigningInfo> {
    let zip = ZipArchive::parse(apk).map_err(|_| InvalidData)?;
    let signing = metadata(zip.trailing_data())?;
    Ok(signing.info())
}

/// Public certificate metadata of an APK that was verified now, reusing a
/// SHA-256 hex digest computed over the exact same immutable `apk` slice.
pub(crate) fn verified_signing_info_with_digest(
    apk: &[u8],
    verified: &VerifiedSignature,
    digest: &str,
) -> io::Result<SigningInfo> {
    let signing = authenticated_with_digest(apk, verified, digest)?;
    Ok(signing.info())
}

/// Like [`verified_signing_info_with_digest`], reading only the APK Signing
/// Block from `file` (bounded to 1 MiB) instead of materializing the whole APK.
#[cfg(feature = "keystore")]
pub(crate) fn verified_signing_info_from_file(
    file: &std::fs::File,
    verified: &VerifiedSignature,
    digest: &str,
) -> io::Result<SigningInfo> {
    let len = file.metadata()?.len();
    if len > MAX_APK_SIZE || digest != verified.sha256 {
        return Err(PermissionDenied.into());
    }
    if verified.signers.len() != 1 {
        return Err(Unsupported.into());
    }
    let tail = super::file::apk_sig_block_from_file(file, MIB)?;
    let signing = metadata(&tail)?;
    signing.check(verified)?;
    Ok(signing.info())
}

/// The Settings serializer supports only one current certificate. Match its interpretation of the verified APK to the apksig
/// result before serializing any public-key or certificate metadata.
pub(in super::super) fn authenticated<'a>(
    apk: &'a [u8],
    verified: &VerifiedSignature,
) -> io::Result<Signing<'a>> {
    authenticated_with_digest(apk, verified, &sha256_hex(apk))
}

fn authenticated_with_digest<'a>(
    apk: &'a [u8],
    verified: &VerifiedSignature,
    digest: &str,
) -> io::Result<Signing<'a>> {
    if apk.len() as u64 > MAX_APK_SIZE || digest != verified.sha256 {
        return Err(PermissionDenied.into());
    }
    if verified.signers.len() != 1 {
        return Err(Unsupported.into());
    }
    let zip = ZipArchive::parse(apk).map_err(|_| InvalidData)?;
    let signing = metadata(zip.trailing_data())?;
    signing.check(verified)?;
    Ok(signing)
}
