//! Public metadata for Settings.writePackageLPr, only for exact APKs
//! already reviewed and pinned by admission. Never a signature verifier.
#![cfg_attr(not(test), expect(dead_code, reason = "G6.7 temporary package writer"))]
use crate::{
    android::{
        admission::AdmittedApp,
        package::{DEVICE_SDK, MAX_APK_SIZE},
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
    if apk.len() as u64 > MAX_APK_SIZE || sha256_hex(apk) != app.digest() {
        return Err(PermissionDenied.into());
    }
    let zip = ZipArchive::parse(apk).map_err(|_| InvalidData)?;
    let signing = metadata(zip.trailing_data())?;
    if sha256_hex(signing.certificate) != app.signer() {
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
fn metadata(tail: &[u8]) -> io::Result<Signing<'_>> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::android::package::read_file;

    #[test]
    #[ignore = "local admitted installations"]
    fn admitted_signing_records() -> io::Result<()> {
        let mut schemes = std::collections::BTreeSet::new();
        for app in AdmittedApp::all() {
            let path = std::path::Path::new("target/differential")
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
