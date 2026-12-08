//! fs-verity v1, SHA-256, no salt, 4096-byte blocks (Android VerityUtils).
use sha2::{Digest, Sha256};

const BLOCK: usize = 4096;
pub(in crate::subsystems::linux) type Hash = [u8; 32];

fn block_hash(data: &[u8]) -> Hash {
    let mut block = [0u8; BLOCK];
    block[..data.len()].copy_from_slice(data);
    Sha256::digest(block).into()
}

pub(in crate::subsystems::linux) fn measure(data: &[u8]) -> Hash {
    let mut level: Vec<u8> = data.chunks(BLOCK).flat_map(block_hash).collect();
    while level.len() > 32 {
        level = level.chunks(BLOCK).flat_map(block_hash).collect();
    }
    let mut descriptor = [0u8; 256];
    descriptor[..3].copy_from_slice(&[1, 1, 12]);
    descriptor[8..16].copy_from_slice(&(data.len() as u64).to_le_bytes());
    descriptor[16..16 + level.len()].copy_from_slice(&level);
    Sha256::digest(descriptor).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_android_libfsverity_at_tree_boundaries() {
        let reference =
            include_str!("../../../../tests/fixtures/system-server/verity-digests.android15");
        let mut count = 0;
        for line in reference.lines() {
            let (size, expected) = line.split_once(' ').unwrap();
            let bytes: Vec<_> = (0..size.parse::<usize>().unwrap())
                .map(|i| ((i * 31 + 7) % 251) as u8)
                .collect();
            let actual: String = measure(&bytes).iter().map(|b| format!("{b:02x}")).collect();
            assert_eq!(actual, expected, "size={size}");
            count += 1;
        }
        assert_eq!(count, 8);
    }
}
