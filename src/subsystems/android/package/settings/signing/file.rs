//! Read the bounded signing block immediately before the ZIP central directory.
use crate::shared::codecs::zip::ZipArchive;
use std::{fs::File, io, os::unix::fs::FileExt};

pub(super) fn apk_sig_block_from_file(file: &File, limit: u64) -> io::Result<Vec<u8>> {
    let cd_offset = ZipArchive::directory_offset_from_file(file)?;
    if cd_offset < 24 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let read = |offset: u64, size: usize| -> io::Result<Vec<u8>> {
        let mut bytes = vec![0; size];
        file.read_exact_at(&mut bytes, offset)?;
        Ok(bytes)
    };
    let footer = read(cd_offset - 24, 24)?;
    if &footer[8..] != b"APK Sig Block 42" {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let size = u64::from_le_bytes(footer[..8].try_into().expect("eight bytes"));
    let total = size.checked_add(8).ok_or(io::ErrorKind::InvalidData)?;
    if size < 24 || total > cd_offset || total > limit {
        return Err(io::ErrorKind::InvalidData.into());
    }
    read(cd_offset - total, total as usize)
}

#[cfg(test)]
mod tests {
    use super::apk_sig_block_from_file;
    use std::io::ErrorKind::InvalidData;

    #[test]
    fn apk_sig_block_from_file_bounds_and_rejects_invalid() {
        // Stored ZIP with a single entry a.txt containing abc.
        let zip: &[u8] = &[
            80, 75, 3, 4, 20, 0, 0, 0, 0, 0, 0, 0, 33, 0, 194, 65, 36, 53, 3, 0, 0, 0, 3, 0, 0, 0,
            5, 0, 0, 0, 97, 46, 116, 120, 116, 97, 98, 99, 80, 75, 1, 2, 20, 3, 20, 0, 0, 0, 0, 0,
            0, 0, 33, 0, 194, 65, 36, 53, 3, 0, 0, 0, 3, 0, 0, 0, 5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 128, 1, 0, 0, 0, 0, 97, 46, 116, 120, 116, 80, 75, 5, 6, 0, 0, 0, 0, 1, 0, 1, 0, 51,
            0, 0, 0, 38, 0, 0, 0, 0, 0,
        ];
        let cd_offset =
            u32::from_le_bytes(zip[zip.len() - 6..zip.len() - 2].try_into().unwrap()) as usize;
        let payload = b"pairdata12345678";
        let size = (payload.len() + 24) as u64;
        let mut block = Vec::new();
        block.extend_from_slice(&size.to_le_bytes());
        block.extend_from_slice(payload);
        block.extend_from_slice(&size.to_le_bytes());
        block.extend_from_slice(b"APK Sig Block 42");
        let new_cd_offset = (cd_offset + block.len()) as u32;
        let mut with_block = zip[..cd_offset].to_vec();
        with_block.extend_from_slice(&block);
        with_block.extend_from_slice(&zip[cd_offset..]);
        let eocd_cd = with_block.len() - 6;
        with_block[eocd_cd..eocd_cd + 4].copy_from_slice(&new_cd_offset.to_le_bytes());

        let path = std::env::temp_dir().join(format!("aether-sigblock-{}.apk", std::process::id()));
        std::fs::write(&path, &with_block).unwrap();
        let file = std::fs::File::open(&path).unwrap();
        let extracted = apk_sig_block_from_file(&file, 1024).unwrap();
        assert_eq!(extracted, block);
        // Oversized limit rejected.
        assert_eq!(
            apk_sig_block_from_file(&file, 16).unwrap_err().kind(),
            InvalidData
        );

        // Missing magic rejected.
        std::fs::write(&path, &zip).unwrap();
        let plain = std::fs::File::open(&path).unwrap();
        assert_eq!(
            apk_sig_block_from_file(&plain, 1024).unwrap_err().kind(),
            InvalidData
        );
        let _ = std::fs::remove_file(&path);
    }
}
