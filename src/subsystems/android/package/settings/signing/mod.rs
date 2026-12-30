//! Public metadata for Settings.writePackageLPr, only for exact APKs
//! already reviewed and pinned by admission. Never a signature verifier.
mod authentication;
#[cfg(feature = "keystore")]
mod file;
mod keys;
mod metadata;

#[cfg(feature = "keystore")]
pub(crate) use authentication::verified_signing_info_from_file;
pub(super) use authentication::{admitted, authenticated};
pub(crate) use authentication::{
    platform_signing_info, signing_info_with_digest, verified_signing_info_with_digest,
};
pub(super) use metadata::metadata;
#[cfg(test)]
use metadata::{for_device, single};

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

/// Fresh document, one current signing key per package. No removals, so the
/// nth distinct public key creates the nth singleton set. Certificates are
/// indexed separately, in the order in which Settings writes packages.
#[derive(Default)]
pub(super) struct Tables<'a> {
    keys: Vec<&'a [u8]>,
    certificates: Vec<&'a [u8]>,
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
