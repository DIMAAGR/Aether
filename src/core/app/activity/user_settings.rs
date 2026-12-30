//! User settings shared by first unlock and the managed session.

use super::private_files;
use crate::core::constants::android::storage as storage_paths;
use std::{fs::File, io, os::unix::fs::MetadataExt};

pub(super) fn user_directory(volume: &File) -> io::Result<File> {
    let mut dir = private_files::open_directory(volume, b"data")?;
    for part in [b"system".as_slice(), b"users", b"0"] {
        dir = private_files::open_directory(&dir, part)?;
    }
    Ok(dir)
}

fn read(directory: &File, name: &str) -> io::Result<Vec<u8>> {
    private_files::read_object(directory, name.as_bytes(), storage_paths::MAX_SETTINGS_XML)
        .map(|(bytes, _)| bytes)
}

pub(super) fn system(directory: &File) -> io::Result<Vec<u8>> {
    read(directory, storage_paths::SYSTEM_SETTINGS)
}

pub(super) fn secure(directory: &File) -> io::Result<Vec<u8>> {
    read(directory, storage_paths::SECURE_SETTINGS)
}

/// The caller revalidates the volume. Read through the retained descriptor
/// only after checking that the current user path still identifies it.
pub(super) fn secure_after_recheck(directory: &File, volume: &File) -> io::Result<Vec<u8>> {
    let current = user_directory(volume)?.metadata()?;
    let pinned = directory.metadata()?;
    if (pinned.dev(), pinned.ino()) != (current.dev(), current.ino()) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    secure(directory)
}

#[cfg(test)]
mod reconstrucao {
    use super::{secure_after_recheck, user_directory};
    use crate::platforms::{private_files, process};
    use std::fs::{self, File};
    use std::io;
    use std::os::unix::fs::DirBuilderExt;

    #[test]
    fn secure_settings_follow_writes_but_not_directory_replacement() -> io::Result<()> {
        let mut nonce = [0; 16];
        process::entropy(&mut nonce)?;
        let base =
            std::env::temp_dir().join(format!("settings-{:032x}", u128::from_ne_bytes(nonce)));
        fs::DirBuilder::new().mode(0o700).create(&base)?;
        let path = base.join("data/system/users/0");
        fs::create_dir_all(&path)?;
        let root = File::open(&base)?;
        let user = File::open(&path)?;
        let pinned = user_directory(&root)?;
        let system = b"settings_system.xml";
        private_files::publish(&user, system, b"audio", false)?;
        assert_eq!(super::system(&pinned)?, b"audio");
        let limit = super::storage_paths::MAX_SETTINGS_XML;
        private_files::publish(&user, system, &vec![0; limit + 1], true)?;
        assert!(super::system(&pinned).is_err());
        let name = b"settings_secure.xml";
        private_files::publish(&user, name, b"first", false)?;
        assert_eq!(secure_after_recheck(&pinned, &root)?, b"first");
        private_files::publish(&user, name, b"second", true)?;
        assert_eq!(secure_after_recheck(&pinned, &root)?, b"second");
        let other = base.join("other");
        let other_user = other.join("data/system/users/0");
        fs::create_dir_all(&other_user)?;
        private_files::publish(&File::open(&other_user)?, name, b"second", false)?;
        let mismatch = secure_after_recheck(&pinned, &File::open(other)?);
        assert_eq!(
            mismatch.unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
        assert_eq!(secure_after_recheck(&pinned, &root)?, b"second");
        fs::rename(&path, path.with_extension("old"))?;
        fs::create_dir(&path)?;
        private_files::publish(&File::open(&path)?, name, b"second", false)?;
        let result = secure_after_recheck(&pinned, &root);
        fs::remove_dir_all(base)?;
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::PermissionDenied);
        Ok(())
    }
}
