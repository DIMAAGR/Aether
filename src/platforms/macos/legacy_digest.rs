//! CommonCrypto compatibility checksum for legacy file formats.
//! Never used for admission, authentication, or integrity checks.
use std::{ffi::c_void, io};

unsafe extern "C" {
    // CommonDigest.h: CC_LONG is uint32_t. The one-shot API returns md.
    fn CC_SHA1(data: *const c_void, len: u32, md: *mut u8) -> *mut u8;
    fn CC_MD5(data: *const c_void, len: u32, md: *mut u8) -> *mut u8;
}

pub(crate) fn md5(data: &[u8]) -> io::Result<[u8; 16]> {
    let len = u32::try_from(data.len()).map_err(|_| io::ErrorKind::InvalidInput)?;
    let mut bytes = [0; 16];
    // SAFETY: as in sha1, with CC_MD5_DIGEST_LENGTH bytes of output.
    let result = unsafe { CC_MD5(data.as_ptr().cast(), len, bytes.as_mut_ptr()) };
    if result != bytes.as_mut_ptr() {
        return Err(io::Error::other("CC_MD5"));
    }
    Ok(bytes)
}

pub(crate) fn sha1(data: &[u8]) -> io::Result<[u8; 20]> {
    let len = u32::try_from(data.len()).map_err(|_| io::ErrorKind::InvalidInput)?;
    let mut bytes = [0; 20];
    // SAFETY: input stays readable for len bytes and the separate, exclusive
    // output has CC_SHA1_DIGEST_LENGTH bytes. Both live through this synchronous
    // call. Neither pointer escapes, no shared state or allocation to release.
    let result = unsafe { CC_SHA1(data.as_ptr().cast(), len, bytes.as_mut_ptr()) };
    if result != bytes.as_mut_ptr() {
        return Err(io::Error::other("CC_SHA1"));
    }
    Ok(bytes)
}
