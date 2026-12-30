//! The system font map of Android 15 r1, built once and shared with every app.
//!
//! FontManagerService serializes the map and `bindApplication` hands it to the app, which then
//! opens a font file only when it draws with it. QuickCore has no FontManagerService, so it
//! hands out the map the original service made from the same pinned fonts (AET-043).
use crate::core::constants::android::memory::SHM_ALIGNMENT;
use crate::core::constants::profile as profile_paths;
use crate::{platforms::memory::file, shared::algorithms::digest::sha256_hex};
use std::{
    fs::File,
    io::{self, Read},
    os::unix::fs::OpenOptionsExt,
    path::Path,
    sync::Arc,
};

const DIGEST: &str = "9dd7c9a01a5bb6faff29aab639506479a1a2331018338eedf8b9180f2450308c";
const SIZE: u64 = 554_962;

/// A read-only memory object with the map, and its exact size.
pub(super) fn map() -> io::Result<(Arc<File>, u64)> {
    let store = crate::platforms::runtime::root().join(profile_paths::SHA256_STORE);
    let path = store.join(&DIGEST[..2]).join(DIGEST);
    share(&path, DIGEST, SIZE)
        .map_err(|error| io::Error::new(error.kind(), format!("system font map: {error}")))
}

fn share(path: &Path, digest: &str, size: u64) -> io::Result<(Arc<File>, u64)> {
    // Reject a substituted pipe before the app's bind waits for a writer.
    let input = File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    if !input.metadata()?.is_file() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut bytes = Vec::with_capacity(size as usize + 1);
    input.take(size + 1).read_to_end(&mut bytes)?;
    // The checked bytes are the ones copied: the file is not read again.
    if bytes.len() as u64 != size || sha256_hex(&bytes) != digest {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let length = size.next_multiple_of(SHM_ALIGNMENT);
    let (writer, reader) = file::shared_memory(length, true)?;
    let mut view = file::Pixels::canvas(&writer, length)?;
    for (word, chunk) in view.pixels().iter_mut().zip(bytes.chunks(4)) {
        let mut raw = [0; 4];
        raw[..chunk.len()].copy_from_slice(chunk);
        *word = u32::from_ne_bytes(raw);
    }
    // No writable view or descriptor is left when the app receives it.
    drop((view, writer));
    Ok((Arc::new(reader.ok_or(io::ErrorKind::InvalidData)?), size))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_pinned_map_is_shared_and_never_for_writing() -> io::Result<()> {
        let mut nonce = [0; 16];
        crate::platforms::process::entropy(&mut nonce)?;
        let path = std::env::temp_dir().join(format!("fonts-{:x}", u128::from_ne_bytes(nonce)));
        let bytes: Vec<u8> = (0..20_003u32).map(|n| (n % 251) as u8).collect();
        let (digest, size) = (sha256_hex(&bytes), bytes.len() as u64);
        std::fs::write(&path, &bytes)?;
        let (memory, length) = share(&path, &digest, size)?;
        assert_eq!(length, size);
        assert!(file::readonly_shm(&memory, 32768)?);
        assert!(file::Pixels::canvas(&memory, 32768).is_err());
        let mut words = vec![0; 8192];
        file::Pixels::source(&memory, 32768)?.read(0, &mut words);
        let shared: Vec<u8> = words.iter().flat_map(|word| word.to_ne_bytes()).collect();
        assert_eq!(shared[..bytes.len()], bytes);
        assert!(shared[bytes.len()..].iter().all(|byte| *byte == 0));

        for (digest, size) in [
            (sha256_hex(b"other"), size),
            (digest.clone(), size - 1),
            (digest.clone(), size + 1),
        ] {
            assert!(share(&path, &digest, size).is_err());
        }
        let mut changed = bytes.clone();
        changed[17] ^= 1;
        std::fs::write(&path, &changed)?;
        assert!(share(&path, &digest, size).is_err());
        std::fs::remove_file(&path)?;
        assert_eq!(
            share(&path, &digest, size).unwrap_err().kind(),
            io::ErrorKind::NotFound
        );
        Ok(())
    }
}
