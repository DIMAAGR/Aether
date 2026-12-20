use crate::platforms::process::entropy;
use std::io;

/// `UUID.randomUUID().toString()`.
pub(super) fn random_v4() -> io::Result<[u8; 36]> {
    Ok(label(random_bytes()?))
}

pub(super) fn random_bytes() -> io::Result<[u8; 16]> {
    let mut bytes = [0u8; 16];
    entropy(&mut bytes)?;
    bytes[6] = bytes[6] & 0x0f | 0x40;
    bytes[8] = bytes[8] & 0x3f | 0x80;
    Ok(bytes)
}

pub(super) fn label(bytes: [u8; 16]) -> [u8; 36] {
    let mut label = [0u8; 36];
    let mut at = 0;
    for (i, byte) in bytes.iter().enumerate() {
        if matches!(i, 4 | 6 | 8 | 10) {
            label[at] = b'-';
            at += 1;
        }
        for nibble in [byte >> 4, byte & 15] {
            label[at] = b"0123456789abcdef"[nibble as usize];
            at += 1;
        }
    }
    label
}
