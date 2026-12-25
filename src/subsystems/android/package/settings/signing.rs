//! Public metadata for Settings.writePackageLPr, only for exact APKs
//! already reviewed and pinned by admission. Never a signature verifier.
use super::entry::Document;
use crate::{
    android::{
        admission::AdmittedApp,
        package::{
            DEVICE_SDK, MAX_APK_SIZE,
            parcel_info::SigningInfo,
            signature::{Scheme, VerifiedSignature},
        },
    },
    shared::{algorithms::digest::sha256_hex, codecs::zip::ZipArchive},
};
use std::io::{
    self,
    ErrorKind::{InvalidData, PermissionDenied, Unsupported},
};

pub(super) struct Signing<'a> {
    pub(super) scheme: i32,
    pub(super) certificate: &'a [u8],
    pub(super) public_key: &'a [u8],
}

pub(super) fn admitted(apk: &[u8], app: AdmittedApp) -> io::Result<Signing<'_>> {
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
    Ok(SigningInfo {
        scheme: signing.scheme,
        certificate: signing.certificate.to_vec(),
    })
}

/// The same, of the platform APK, which the caller checked against its pin.
pub(crate) fn platform_signing_info(apk: &[u8]) -> io::Result<SigningInfo> {
    let zip = ZipArchive::parse(apk).map_err(|_| InvalidData)?;
    let signing = metadata(zip.trailing_data())?;
    Ok(SigningInfo {
        scheme: signing.scheme,
        certificate: signing.certificate.to_vec(),
    })
}

/// Public certificate metadata of an APK that was verified now, reusing a
/// SHA-256 hex digest computed over the exact same immutable `apk` slice.
pub(crate) fn verified_signing_info_with_digest(
    apk: &[u8],
    verified: &VerifiedSignature,
    digest: &str,
) -> io::Result<SigningInfo> {
    let signing = authenticated_with_digest(apk, verified, digest)?;
    Ok(SigningInfo {
        scheme: signing.scheme,
        certificate: signing.certificate.to_vec(),
    })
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
    let [signer] = verified.signers.as_slice() else {
        return Err(Unsupported.into());
    };
    if !verified.lineage.is_empty() {
        return Err(Unsupported.into());
    }
    let scheme = match verified.scheme {
        Scheme::V2 => 2,
        Scheme::V3 => 3,
        Scheme::V31 => return Err(Unsupported.into()),
    };
    let tail = ZipArchive::apk_sig_block_from_file(file, 1024 * 1024)?;
    let signing = metadata(&tail)?;
    if signing.scheme != scheme || sha256_hex(signing.certificate) != *signer {
        return Err(PermissionDenied.into());
    }
    Ok(SigningInfo {
        scheme: signing.scheme,
        certificate: signing.certificate.to_vec(),
    })
}

/// The Settings serializer supports only one current certificate, without
/// rotation. Match its interpretation of the verified APK to the apksig
/// result before serializing any public-key or certificate metadata.
pub(super) fn authenticated<'a>(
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
    let [signer] = verified.signers.as_slice() else {
        return Err(Unsupported.into());
    };
    if !verified.lineage.is_empty() {
        return Err(Unsupported.into());
    }
    let scheme = match verified.scheme {
        Scheme::V2 => 2,
        Scheme::V3 => 3,
        Scheme::V31 => return Err(Unsupported.into()),
    };
    let zip = ZipArchive::parse(apk).map_err(|_| InvalidData)?;
    let signing = metadata(zip.trailing_data())?;
    if signing.scheme != scheme || sha256_hex(signing.certificate) != *signer {
        return Err(PermissionDenied.into());
    }
    Ok(signing)
}

fn take<const N: usize>(data: &mut &[u8]) -> io::Result<[u8; N]> {
    let (value, rest) = data.split_first_chunk().ok_or(InvalidData)?;
    *data = rest;
    Ok(*value)
}

fn word(data: &mut &[u8]) -> io::Result<u32> {
    Ok(u32::from_le_bytes(take(data)?))
}

fn prefix<'a>(data: &mut &'a [u8], len: usize) -> io::Result<&'a [u8]> {
    let (value, rest) = data.split_at_checked(len).ok_or(InvalidData)?;
    *data = rest;
    Ok(value)
}

fn field<'a>(data: &mut &'a [u8]) -> io::Result<&'a [u8]> {
    let len = word(data)? as usize;
    prefix(data, len)
}

// ApkSigningBlockUtils.findApkSigningBlock / findApkSignatureSchemeBlock.
pub(super) fn metadata(tail: &[u8]) -> io::Result<Signing<'_>> {
    let footer = tail.strip_suffix(b"APK Sig Block 42").ok_or(InvalidData)?;
    let (rest, size) = footer.split_last_chunk::<8>().ok_or(InvalidData)?;
    let len = usize::try_from(u64::from_le_bytes(*size)).map_err(|_| InvalidData)?;
    // Size excludes the leading size but includes the footer and magic.
    let span = len.checked_sub(16).ok_or(InvalidData)?;
    let start = rest.len().checked_sub(span).ok_or(InvalidData)?;
    let block = &rest[start..];
    let mut pairs = block.strip_prefix(size).ok_or(InvalidData)?;
    let (mut v2, mut v3) = (None, None);
    while !pairs.is_empty() {
        let len = u64::from_le_bytes(take(&mut pairs)?);
        let mut pair = prefix(&mut pairs, usize::try_from(len).map_err(|_| InvalidData)?)?;
        let slot = match word(&mut pair)? {
            0x7109871a => &mut v2,
            0xf05368c0 => &mut v3,
            0x1b93ad61 => return Err(Unsupported.into()), // v3.1 rotation
            _ => continue,
        };
        if slot.replace(pair).is_some() {
            return Err(InvalidData.into());
        }
    }
    match (v3, v2) {
        (Some(bytes), _) => single(bytes, 3),
        (None, Some(bytes)) => single(bytes, 2),
        _ => Err(Unsupported.into()),
    }
}

// Only the single current signer, without rotation, in the pinned profile.
fn single(mut bytes: &[u8], scheme: i32) -> io::Result<Signing<'_>> {
    let mut signers = field(&mut bytes)?;
    let mut signer = field(&mut signers)?;
    if !bytes.is_empty() || !signers.is_empty() {
        return Err(Unsupported.into());
    }
    let mut signed = field(&mut signer)?;
    field(&mut signed)?; // digests were verified at admission
    let mut certificates = field(&mut signed)?;
    let certificate = field(&mut certificates)?;
    if certificate.is_empty() || !certificates.is_empty() {
        return Err(Unsupported.into());
    }
    if scheme == 3 {
        let range = (word(&mut signer)?, word(&mut signer)?);
        if range != (word(&mut signed)?, word(&mut signed)?)
            || !(range.0..=range.1).contains(&(DEVICE_SDK as u32))
        {
            return Err(Unsupported.into());
        }
    }
    let attrs = field(&mut signed)?;
    // The v2 encoder may append one empty length-prefixed field.
    if !attrs.is_empty() || !(signed.is_empty() || scheme == 2 && signed == [0; 4]) {
        return Err(Unsupported.into());
    }
    field(&mut signer)?; // signatures
    let public_key = field(&mut signer)?;
    if public_key.is_empty() || !signer.is_empty() {
        return Err(InvalidData.into());
    }
    Ok(Signing {
        scheme,
        certificate,
        public_key,
    })
}

/// Fresh document, one current signing key per package. No removals, so the
/// nth distinct public key creates the nth singleton set. Certificates are
/// indexed separately, in the order in which Settings writes packages.
#[derive(Default)]
pub(super) struct Tables<'a> {
    keys: Vec<&'a [u8]>,
    certificates: Vec<&'a [u8]>,
}

impl<'a> Tables<'a> {
    pub(super) fn install(&mut self, identity: &Signing<'a>) -> io::Result<()> {
        let key = identity.public_key;
        if key.is_empty() || key.len() > u16::MAX as usize {
            return Err(InvalidData.into());
        }
        if !self.keys.contains(&key) {
            self.keys.push(key);
        }
        Ok(())
    }

    pub(super) fn package(&mut self, doc: &mut Document, identity: &Signing<'a>) -> io::Result<()> {
        let key = self
            .keys
            .iter()
            .position(|&k| k == identity.public_key)
            .ok_or(InvalidData)?;
        self.signatures(doc, identity)?;
        doc.emit(0x32, b"proper-signing-keyset", &[])?;
        doc.emit(0x8f, b"identifier", &(key as i64 + 1).to_be_bytes())?;
        doc.emit(0x33, b"proper-signing-keyset", &[])
    }

    pub(super) fn signatures(
        &mut self,
        doc: &mut Document,
        identity: &Signing<'a>,
    ) -> io::Result<()> {
        let cert = identity.certificate;
        if cert.is_empty() || cert.len() > u16::MAX as usize {
            return Err(InvalidData.into());
        }
        let index = self
            .certificates
            .iter()
            .position(|&c| c == cert)
            .unwrap_or(self.certificates.len());
        doc.emit(0x32, b"sigs", &[])?;
        doc.emit(0x6f, b"count", &1i32.to_be_bytes())?;
        doc.emit(0x6f, b"schemeVersion", &identity.scheme.to_be_bytes())?;
        doc.emit(0x32, b"cert", &[])?;
        doc.emit(
            0x6f,
            b"index",
            &i32::try_from(index).map_err(|_| InvalidData)?.to_be_bytes(),
        )?;
        if index == self.certificates.len() {
            doc.emit(0x4f, b"key", cert)?;
            self.certificates.push(cert);
        }
        doc.emit(0x33, b"cert", &[])?;
        doc.emit(0x33, b"sigs", &[])?;
        Ok(())
    }

    pub(super) fn finish(self, doc: &mut Document) -> io::Result<()> {
        doc.emit(0x32, b"keyset-settings", &[])?;
        doc.emit(0x6f, b"version", &1i32.to_be_bytes())?;
        doc.emit(0x32, b"keys", &[])?;
        for (id, key) in (1i64..).zip(&self.keys) {
            doc.emit(0x32, b"public-key", &[])?;
            doc.emit(0x8f, b"identifier", &id.to_be_bytes())?;
            doc.emit(0x5f, b"value", key)?;
            doc.emit(0x33, b"public-key", &[])?;
        }
        doc.emit(0x33, b"keys", &[])?;
        doc.emit(0x32, b"keysets", &[])?;
        let count = self.keys.len() as i64;
        for id in 1..=count {
            doc.emit(0x32, b"keyset", &[])?;
            doc.emit(0x8f, b"identifier", &id.to_be_bytes())?;
            doc.emit(0x32, b"key-id", &[])?;
            doc.emit(0x8f, b"identifier", &id.to_be_bytes())?;
            doc.emit(0x33, b"key-id", &[])?;
            doc.emit(0x33, b"keyset", &[])?;
        }
        doc.emit(0x33, b"keysets", &[])?;
        for name in [b"lastIssuedKeyId".as_slice(), b"lastIssuedKeySetId"] {
            doc.emit(0x32, name, &[])?;
            doc.emit(0x8f, b"value", &count.to_be_bytes())?;
            doc.emit(0x33, name, &[])?;
        }
        doc.emit(0x33, b"keyset-settings", &[])
    }
}

#[cfg(test)]
pub(super) fn compare_signing(
    xml: &[u8],
    system: &[super::ImageApk],
    app: AdmittedApp,
    apk: &[u8],
) -> io::Result<()> {
    use crate::android::{binary_xml::package_sections, binder::bundle::java_hash};
    let mut rows = Vec::new();
    for apk in system {
        let name = apk.name();
        let bytes = &apk.bytes;
        let zip = ZipArchive::parse(bytes).map_err(|_| InvalidData)?;
        rows.push((name, metadata(zip.trailing_data())?));
    }
    rows.push((app.package(), admitted(apk, app)?));
    let mut tables = Tables::default();
    let mut packages = std::collections::BTreeMap::new();
    for (name, identity) in rows {
        tables.install(&identity)?;
        assert!(packages.insert(java_hash(name), identity).is_none());
    }
    let mut doc = Document::default();
    for identity in packages.into_values() {
        tables.package(&mut doc, &identity)?;
    }
    tables.finish(&mut doc)?;
    let expected = package_sections(xml, false)?;
    assert_eq!(doc.bytes.len(), expected.len());
    assert!(doc.bytes == expected);
    println!("{} packages, {} bytes", system.len() + 1, expected.len());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::android::package::read_file;

    #[test]
    fn key_installation_and_certificate_emission_are_independent() -> io::Result<()> {
        let mut tables = Tables::default();
        let mut doc = Document::default();
        let first = Signing {
            scheme: 3,
            certificate: b"first",
            public_key: b"shared",
        };
        let second = Signing {
            scheme: 3,
            certificate: b"second",
            public_key: b"shared",
        };
        assert!(tables.package(&mut doc, &first).is_err());
        assert!(doc.bytes.is_empty());
        tables.install(&first)?;
        tables.install(&second)?;
        tables.package(&mut doc, &second)?;
        tables.package(&mut doc, &first)?;
        tables.package(&mut doc, &second)?;
        assert_eq!(tables.keys.len(), 1);
        assert_eq!(tables.certificates, [second.certificate, first.certificate]);
        assert_eq!(doc.bytes.windows(6).filter(|v| *v == b"second").count(), 1);
        tables.finish(&mut doc)
    }

    #[test]
    #[ignore = "local admitted installations"]
    fn admitted_signing_records() -> io::Result<()> {
        let mut schemes = std::collections::BTreeSet::new();
        for app in AdmittedApp::all() {
            let path = std::path::Path::new("essentials/apps")
                .join(format!("installed-{}", app.package()))
                .join(app.file());
            if !path.exists() {
                continue;
            }
            let mut apk = read_file(&path).map_err(io::Error::other)?;
            let data = admitted(&apk, app)?;
            assert!(!data.public_key.is_empty());
            let zip = ZipArchive::parse(&apk).map_err(|_| InvalidData)?;
            let tail = zip.trailing_data();
            for n in [0, 1, 8, 16, 24] {
                assert!(metadata(&tail[..n]).is_err());
            }
            schemes.insert(data.scheme);
            println!("{} v{}", app.package(), data.scheme);
            apk.pop();
            assert!(matches!(admitted(&apk,app),Err(e) if e.kind()==PermissionDenied));
        }
        assert_eq!(schemes, std::collections::BTreeSet::from([2, 3]));
        Ok(())
    }

    #[test]
    fn duplicate_blocks_and_rotation_are_outside_the_profile() {
        for ids in [&[0x7109871au32, 0x7109871a][..], &[0x1b93ad61][..]] {
            let mut bytes = Vec::new();
            let size = (24 + ids.len() as u64 * 12).to_le_bytes();
            bytes.extend(size);
            for id in ids {
                bytes.extend(4u64.to_le_bytes());
                bytes.extend(id.to_le_bytes());
            }
            bytes.extend(size);
            bytes.extend(b"APK Sig Block 42");
            let error = metadata(&bytes).err().unwrap();
            assert_eq!(
                error.kind(),
                if ids.len() == 1 {
                    Unsupported
                } else {
                    InvalidData
                }
            );
        }
    }

    #[test]
    fn incomplete_or_ambiguous_records_are_rejected() {
        assert!(metadata(b"APK Sig Block 42").is_err());
        assert!(metadata(b"\xff\xff\xff\xff\xff\xff\xff\xffAPK Sig Block 42").is_err());
        assert!(single(&[0; 4], 2).is_err());
        assert!(single(&[8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], 3).is_err());
    }
}
