//! Decode public package metadata for the selected device. These readers
//! do not authorize an APK or publish any settings.
use super::*;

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
pub(in super::super) fn metadata(tail: &[u8]) -> io::Result<Signing<'_>> {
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

pub(super) fn single(mut bytes: &[u8]) -> io::Result<Signing<'_>> {
    let mut signers = field(&mut bytes)?;
    let signer = field(&mut signers)?;
    if !bytes.is_empty() || !signers.is_empty() {
        return Err(Unsupported.into());
    }
    one(signer, 2)
}

/// The signer of a v3 block whose range has the release of the device. Two of
/// them are an error to Android as well.
pub(super) fn for_device(mut bytes: &[u8]) -> io::Result<Option<&[u8]>> {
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
