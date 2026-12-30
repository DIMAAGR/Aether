//! Private installd wire format. Each endpoint supplies its own trusted fields.
//! Channel ownership, identity checks and deadlines stay with the caller.

/// The first frame has no package data and may precede a queued APP1.
pub(crate) fn registration(device: u64, inode: u64) -> [u8; 20] {
    let mut record = [0; 20];
    record[..4].copy_from_slice(b"ICE1");
    record[4..12].copy_from_slice(&device.to_le_bytes());
    record[12..].copy_from_slice(&inode.to_le_bytes());
    record
}

/// APP1 or OPN1. The admitted package determines the frame length.
pub(crate) fn receipt(
    tag: &[u8; 4],
    uid: u32,
    sdk: i32,
    ce: u64,
    de: u64,
    package: &str,
) -> Vec<u8> {
    use crate::core::constants::android::storage::INSTALL_RECEIPT_HEADER_BYTES;
    let mut record = Vec::with_capacity(INSTALL_RECEIPT_HEADER_BYTES + package.len());
    record.extend_from_slice(tag);
    record.extend(uid.to_le_bytes());
    record.extend(sdk.to_le_bytes());
    record.extend(ce.to_le_bytes());
    record.extend(de.to_le_bytes());
    record.extend_from_slice(package.as_bytes());
    record
}
