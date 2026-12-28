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
    /// `mPastSigningCertificates`, from the oldest to the current one.
    pub(super) past: Vec<(&'a [u8], i32)>,
}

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
    let tail = ZipArchive::apk_sig_block_from_file(file, 1024 * 1024)?;
    let signing = metadata(&tail)?;
    signing.check(verified)?;
    Ok(signing.info())
}

/// The Settings serializer supports only one current certificate. Match its interpretation of the verified APK to the apksig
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
    if verified.signers.len() != 1 {
        return Err(Unsupported.into());
    }
    let zip = ZipArchive::parse(apk).map_err(|_| InvalidData)?;
    let signing = metadata(zip.trailing_data())?;
    signing.check(verified)?;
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
    let (mut v2, mut v3, mut v31) = (None, None, None);
    while !pairs.is_empty() {
        let len = u64::from_le_bytes(take(&mut pairs)?);
        let mut pair = prefix(&mut pairs, usize::try_from(len).map_err(|_| InvalidData)?)?;
        let slot = match word(&mut pair)? {
            0x7109871a => &mut v2,
            0xf05368c0 => &mut v3,
            0x1b93ad61 => &mut v31,
            _ => continue,
        };
        if slot.replace(pair).is_some() {
            return Err(InvalidData.into());
        }
    }
    // `ApkSignatureSchemeV3Verifier`: the block of v3.1 counts first, when it
    // has a signer for this release.
    if let Some(bytes) = v31
        && let Some(signer) = for_device(bytes)?
    {
        return one(signer, 3);
    }
    match (v3, v2) {
        (Some(bytes), _) => one(for_device(bytes)?.ok_or(Unsupported)?, 3),
        (None, Some(bytes)) => single(bytes),
        _ => Err(Unsupported.into()),
    }
}

fn single(mut bytes: &[u8]) -> io::Result<Signing<'_>> {
    let mut signers = field(&mut bytes)?;
    let signer = field(&mut signers)?;
    if !bytes.is_empty() || !signers.is_empty() {
        return Err(Unsupported.into());
    }
    one(signer, 2)
}

/// The signer of a v3 block whose range has the release of the device. Two of
/// them are an error to Android as well.
fn for_device(mut bytes: &[u8]) -> io::Result<Option<&[u8]>> {
    let mut signers = field(&mut bytes)?;
    if !bytes.is_empty() {
        return Err(InvalidData.into());
    }
    let mut found = None;
    while !signers.is_empty() {
        let signer = field(&mut signers)?;
        let mut rest = signer;
        field(&mut rest)?;
        let range = word(&mut rest)?..=word(&mut rest)?;
        if range.contains(&(DEVICE_SDK as u32)) && found.replace(signer).is_some() {
            return Err(Unsupported.into());
        }
    }
    Ok(found)
}

// apksig has already verified every digest and signature in it.
fn one(mut signer: &[u8], scheme: i32) -> io::Result<Signing<'_>> {
    const PROOF_OF_ROTATION: u32 = 0x3ba0_6f8c;
    let mut signed = field(&mut signer)?;
    field(&mut signed)?; // digests
    let mut certificates = field(&mut signed)?;
    let certificate = field(&mut certificates)?;
    if certificate.is_empty() || !certificates.is_empty() {
        return Err(Unsupported.into());
    }
    if scheme == 3 {
        let range = (word(&mut signer)?, word(&mut signer)?);
        if range != (word(&mut signed)?, word(&mut signed)?) {
            return Err(InvalidData.into());
        }
    }
    let mut attrs = field(&mut signed)?;
    // The v2 encoder may append one empty length-prefixed field.
    if !(signed.is_empty() || scheme == 2 && signed == [0; 4]) {
        return Err(Unsupported.into());
    }
    let mut past = Vec::new();
    while !attrs.is_empty() {
        let mut attr = field(&mut attrs)?;
        // Android passes over the ones it does not know.
        if word(&mut attr)? == PROOF_OF_ROTATION && scheme == 3 {
            if !past.is_empty() {
                return Err(InvalidData.into());
            }
            past = proof_of_rotation(attr)?;
            if past.last().is_none_or(|(last, _)| *last != certificate) {
                return Err(InvalidData.into());
            }
        }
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
        past,
    })
}

/// `ApkSigningBlockUtils.verifyProofOfRotationStruct`, from the oldest on.
fn proof_of_rotation(mut bytes: &[u8]) -> io::Result<Vec<(&[u8], i32)>> {
    word(&mut bytes)?; // version
    let mut past = Vec::new();
    while !bytes.is_empty() {
        let mut level = field(&mut bytes)?;
        let mut signed = field(&mut level)?;
        let certificate = field(&mut signed)?;
        let flags = word(&mut level)? as i32;
        if certificate.is_empty() || past.iter().any(|(old, _)| *old == certificate) {
            return Err(InvalidData.into());
        }
        past.push((certificate, flags));
    }
    Ok(past)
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
        doc.emit(0x32, b"sigs", &[])?;
        doc.emit(0x6f, b"count", &1i32.to_be_bytes())?;
        doc.emit(0x6f, b"schemeVersion", &identity.scheme.to_be_bytes())?;
        self.certificate(doc, identity.certificate, None)?;
        if !identity.past.is_empty() {
            doc.emit(0x32, b"pastSigs", &[])?;
            doc.emit(0x6f, b"count", &(identity.past.len() as i32).to_be_bytes())?;
            for (cert, flags) in &identity.past {
                self.certificate(doc, cert, Some(*flags))?;
            }
            doc.emit(0x33, b"pastSigs", &[])?;
        }
        doc.emit(0x33, b"sigs", &[])
    }

    /// `PackageSignatures.writeCertsListXml`: the flags only for a past one.
    fn certificate(
        &mut self,
        doc: &mut Document,
        cert: &'a [u8],
        flags: Option<i32>,
    ) -> io::Result<()> {
        if cert.is_empty() || cert.len() > u16::MAX as usize {
            return Err(InvalidData.into());
        }
        let index = self
            .certificates
            .iter()
            .position(|&c| c == cert)
            .unwrap_or(self.certificates.len());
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
        if let Some(flags) = flags {
            doc.emit(0x6f, b"flags", &flags.to_be_bytes())?;
        }
        doc.emit(0x33, b"cert", &[])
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
            past: Vec::new(),
        };
        let second = Signing {
            scheme: 3,
            certificate: b"second",
            public_key: b"shared",
            past: Vec::new(),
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

    fn sized(parts: &[&[u8]]) -> Vec<u8> {
        let bytes = parts.concat();
        [&(bytes.len() as u32).to_le_bytes()[..], &bytes].concat()
    }

    fn tail(blocks: &[(u32, &[u8])]) -> Vec<u8> {
        let mut pairs = Vec::new();
        for (id, bytes) in blocks {
            pairs.extend((bytes.len() as u64 + 4).to_le_bytes());
            pairs.extend(id.to_le_bytes());
            pairs.extend(*bytes);
        }
        let size = (pairs.len() as u64 + 24).to_le_bytes();
        [&size[..], &pairs, &size, b"APK Sig Block 42"].concat()
    }

    /// A v3 signer for some releases, with the lineage of its certificate.
    fn signer(cert: &[u8], range: (u32, u32), past: &[(&[u8], u32)]) -> Vec<u8> {
        let mut proof = 1u32.to_le_bytes().to_vec();
        for (cert, flags) in past {
            let signed = sized(&[&sized(&[cert]), &[0; 4]]);
            proof.extend(sized(&[&signed, &flags.to_le_bytes(), &[0; 4], &sized(&[b"s"])]));
        }
        let unknown = sized(&[&7u32.to_le_bytes(), b"later"]);
        let attr = sized(&[&0x3ba0_6f8cu32.to_le_bytes(), &proof]);
        let attrs = sized(&[&unknown, if past.is_empty() { b"" } else { &attr }]);
        let range = [range.0.to_le_bytes(), range.1.to_le_bytes()].concat();
        let signed = sized(&[&sized(&[]), &sized(&[&sized(&[cert])]), &range, &attrs]);
        sized(&[&signed, &range, &sized(&[]), &sized(&[b"key"])])
    }

    #[test]
    fn the_block_for_this_release_gives_the_certificate_and_its_past() {
        const V3: u32 = 0xf053_68c0;
        const V31: u32 = 0x1b93_ad61;
        let old = sized(&[&signer(b"old", (28, 32), &[])]);
        let everywhere = sized(&[&signer(b"old", (28, u32::MAX), &[])]);
        let past: [(&[u8], u32); 2] = [(b"old", 23), (b"new", 31)];
        let new = sized(&[&signer(b"new", (33, u32::MAX), &past)]);
        let bytes = tail(&[(V3, &old), (V31, &new)]);
        let read = metadata(&bytes).unwrap();
        assert_eq!((read.scheme, read.certificate), (3, &b"new"[..]));
        assert_eq!(read.past, [(&b"old"[..], 23), (&b"new"[..], 31)]);
        // A key only for later releases leaves the one of v3.
        let later = sized(&[&signer(b"new", (36, u32::MAX), &past)]);
        let bytes = tail(&[(V31, &later), (V3, &everywhere)]);
        let read = metadata(&bytes).unwrap();
        assert!(read.certificate == b"old" && read.past.is_empty());
        for bad in [
            tail(&[(V31, &later), (V3, &old)]),
            tail(&[(V3, &new), (V3, &new)]),
            // The lineage of somebody else, and one that repeats a certificate.
            tail(&[(V3, &sized(&[&signer(b"other", (28, 40), &past)]))]),
            tail(&[(V3, &sized(&[&signer(b"new", (28, 40), &[past[1], past[1]])]))]),
            tail(&[(V31, &sized(&[&new[4..], &new[4..]]))]),
            tail(&[(0x7109_871a, &[]), (0x7109_871a, &[])]),
        ] {
            assert!(metadata(&bad).is_err());
        }
    }

    #[test]
    fn settings_keep_the_past_certificates_with_their_capabilities() -> io::Result<()> {
        let (mut tables, mut doc) = (Tables::default(), Document::default());
        let rotated = Signing {
            scheme: 3,
            certificate: b"newer",
            public_key: b"key",
            past: vec![(b"older", 23), (b"newer", 31)],
        };
        tables.signatures(&mut doc, &rotated)?;
        // Each certificate goes once, in the order of the first mention.
        assert_eq!(tables.certificates, [b"newer", b"older"]);
        for (text, times) in [(b"newer", 1), (b"older", 1), (b"flags", 1)] {
            let found = doc.bytes.windows(5).filter(|v| v == text).count();
            assert_eq!(found, times);
        }
        Ok(())
    }

    #[test]
    fn incomplete_or_ambiguous_records_are_rejected() {
        assert!(metadata(b"APK Sig Block 42").is_err());
        assert!(metadata(b"\xff\xff\xff\xff\xff\xff\xff\xffAPK Sig Block 42").is_err());
        assert!(single(&[0; 4]).is_err());
        assert!(for_device(&[8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]).is_err());
    }
}
