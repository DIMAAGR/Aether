//! APK input shared by diagnostics, Native Probe and activity admission.

use crate::platforms::memory::file::ReadOnlyMap;
#[cfg(feature = "keystore")]
use crate::platforms::private_files as files;
use crate::subsystems::android::package::{self, ApkError, ErrorKind};
use std::{fs::File, io::Read, path::Path};

pub(super) fn with_apk_bytes<T>(
    path: &Path,
    inspect: impl FnOnce(&[u8]) -> Result<T, ApkError>,
) -> Result<T, ApkError> {
    with_open_apk(File::open(path).map_err(ApkError::read)?, &[], inspect)
}

/// Use the descriptor selected by the caller. A regular file maps from zero.
/// For a stream, include the bytes consumed by format detection in the limit.
pub(super) fn with_open_apk<T>(
    file: File,
    prefix: &[u8],
    inspect: impl FnOnce(&[u8]) -> Result<T, ApkError>,
) -> Result<T, ApkError> {
    let metadata = file.metadata().map_err(ApkError::read)?;
    if !metadata.is_file() {
        let bytes = package::read_stream(prefix.chain(file))?;
        return inspect(&bytes);
    }
    let len = metadata.len();
    package::check_apk_size(len)?;
    let changed = || ApkError::new(ErrorKind::Read, "arquivo alterado durante a inspeção");
    if len == 0 {
        return if prefix.is_empty() {
            inspect(&[])
        } else {
            Err(changed())
        };
    }
    let size = usize::try_from(len)
        .map_err(|_| ApkError::new(ErrorKind::Read, "tamanho de APK fora do intervalo"))?;
    let map = ReadOnlyMap::new(file, size).map_err(ApkError::read)?;
    if !map.starts_with(prefix) {
        return Err(changed());
    }
    let result = inspect(&map)?;
    if map.metadata().map_err(ApkError::read)?.len() != len {
        return Err(changed());
    }
    Ok(result)
}

/// Hash a freshly opened APK at offset zero. Each caller retains its own
/// admission policy and takes the initial metadata before the read.
#[cfg(feature = "keystore")]
pub(super) fn digest_open_apk(
    file: &std::fs::File,
    before: &std::fs::Metadata,
    limit: u64,
) -> std::io::Result<String> {
    let digest = crate::shared::algorithms::digest::sha256_stream_hex(file, limit)?;
    files::same_version(before, &file.metadata()?)?;
    Ok(digest)
}

#[cfg(feature = "keystore")]
pub(super) fn diagnostic_digest(path: &Path, limit: u64) -> std::io::Result<String> {
    use std::os::unix::fs::OpenOptionsExt;

    let before = path.symlink_metadata()?;
    if !before.is_file() || before.len() > limit {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    let file = File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    files::same_version(&before, &file.metadata()?)?;
    digest_open_apk(&file, &before, limit)
}

#[cfg(test)]
mod reconstrucao {
    use super::*;
    use std::io::{Read, Write};
    use std::os::fd::OwnedFd;
    use std::os::unix::fs::DirBuilderExt;
    use std::os::unix::net::UnixStream;

    #[cfg(feature = "keystore")]
    #[test]
    fn diagnostic_digest_checks_limit_type_and_version() -> std::io::Result<()> {
        use std::fs;
        use std::io::ErrorKind::InvalidInput;
        let root = std::env::temp_dir().join(format!("aether-digest-{}", std::process::id()));
        fs::DirBuilder::new().mode(0o700).create(&root)?;
        let path = root.join("probe.apk");
        let link = root.join("link.apk");
        fs::write(&path, b"abcd")?;
        std::os::unix::fs::symlink(&path, &link)?;
        let digest = crate::shared::algorithms::digest::sha256_hex(b"abcd");
        assert_eq!(diagnostic_digest(&path, 4)?, digest);
        for (input, limit) in [(&path, 3), (&link, 4), (&root, 4)] {
            assert_eq!(
                diagnostic_digest(input, limit).unwrap_err().kind(),
                InvalidInput
            );
        }
        let file = File::open(&path)?;
        let before = file.metadata()?;
        fs::write(&path, b"changed")?;
        assert!(digest_open_apk(&file, &before, 8).is_err());
        assert!(digest_open_apk(&File::open(&path)?, &file.metadata()?, 4).is_err());
        fs::remove_dir_all(root)
    }

    #[test]
    fn size_limit_includes_the_last_byte() {
        assert!(package::check_apk_size(package::MAX_APK_SIZE).is_ok());
        assert!(package::check_apk_size(package::MAX_APK_SIZE + 1).is_err());
    }

    #[test]
    fn stream_keeps_the_prefix_exactly_once() {
        let (reader, mut writer) = UnixStream::pair().unwrap();
        writer.write_all(b"PK\x03\x04body").unwrap();
        drop(writer);
        let mut file = File::from(OwnedFd::from(reader));
        let mut prefix = [0; 4];
        file.read_exact(&mut prefix).unwrap();
        with_open_apk(file, &prefix, |bytes| {
            assert_eq!(bytes, b"PK\x03\x04body");
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn regular_input_keeps_the_selected_file_and_maps_from_zero() {
        let dir = std::env::temp_dir().join(format!("aether-apk-input-{}", std::process::id()));
        std::fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        let path = dir.join("selected");
        std::fs::write(&path, b"PK\x03\x04original").unwrap();
        let mut file = File::open(&path).unwrap();
        let mut prefix = [0; 4];
        file.read_exact(&mut prefix).unwrap();
        std::fs::rename(&path, dir.join("pinned")).unwrap();
        std::fs::write(&path, b"").unwrap();
        let changed = File::open(dir.join("pinned")).unwrap();
        assert!(with_open_apk::<()>(changed, b"wrong", |_| panic!("changed prefix")).is_err());
        let empty = File::open(&path).unwrap();
        assert!(with_open_apk::<()>(empty, &prefix, |_| panic!("truncated prefix")).is_err());
        with_open_apk(file, &prefix, |bytes| {
            assert_eq!(bytes, b"PK\x03\x04original");
            Ok(())
        })
        .unwrap();
        with_apk_bytes(&path, |bytes| {
            assert!(bytes.is_empty());
            Ok(())
        })
        .unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }
}
