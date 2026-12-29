/// `PackageManagerServiceUtils.getNextCodePath`: two levels named from 16
/// random bytes each, URL-safe Base64 with padding.
pub(crate) fn code_path(package: &str, first: &[u8; 16], second: &[u8; 16]) -> String {
    format!(
        "/data/app/~~{}/{package}-{}",
        base64_url(first),
        base64_url(second)
    )
}

pub(super) fn base64_url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(ALPHABET[(n >> (18 - 6 * i)) as usize & 63]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// `SELinuxMMAC.getSeInfo` for a package that matches no signature stanza,
/// is not privileged and is not on a system partition.
pub(crate) fn default_se_info(seinfo_target_sdk: i32) -> String {
    format!("default:targetSdkVersion={seinfo_target_sdk}")
}
