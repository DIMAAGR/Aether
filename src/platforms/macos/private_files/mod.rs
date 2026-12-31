//! Native file operations by path or by component relative to a private directory.
mod allocation;
mod directory;
mod path;

pub(crate) use allocation::*;
pub(crate) use directory::*;
pub(crate) use path::{open_directory_nofollow, open_read_nofollow_nonblock};

use std::{
    ffi::{CStr, CString},
    fs::File,
    io,
    os::fd::{AsFd, AsRawFd, FromRawFd},
};

pub(crate) fn same_version(
    before: &std::fs::Metadata,
    after: &std::fs::Metadata,
) -> io::Result<()> {
    use std::os::unix::fs::MetadataExt;
    let key = |m: &std::fs::Metadata| {
        (
            m.dev(),
            m.ino(),
            m.len(),
            m.nlink(),
            m.mode(),
            m.uid(),
            m.ctime(),
            m.ctime_nsec(),
            m.mtime(),
            m.mtime_nsec(),
        )
    };
    if key(before) != key(after) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(())
}

pub(crate) fn read_object(dir: &File, name: &[u8], limit: usize) -> io::Result<(Vec<u8>, u64)> {
    use std::os::unix::fs::MetadataExt;
    read_versioned_object(dir, name, limit).map(|(bytes, metadata)| (bytes, metadata.ino()))
}

/// Validate the descriptor, not a prior directory entry. Readers, mappers
/// and streaming hash checks require the same ownership, type, link count
/// and mode. The returned metadata describes the start of the operation.
pub(crate) fn open_private_object(
    dir: &File,
    name: &[u8],
    limit: u64,
) -> io::Result<(File, std::fs::Metadata)> {
    use std::os::unix::fs::MetadataExt;
    let file = open(dir, name, true, false, false)?;
    let metadata = file.metadata()?;
    if !metadata.is_file()
        || metadata.mode() & 0o7777 != 0o600
        || metadata.nlink() != 1
        || metadata.uid() != dir.metadata()?.uid()
        || metadata.len() > limit
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok((file, metadata))
}

/// Read one private object, retaining its source metadata for a later
/// consistency check across a group of files.
pub(crate) fn read_versioned_object(
    dir: &File,
    name: &[u8],
    limit: usize,
) -> io::Result<(Vec<u8>, std::fs::Metadata)> {
    use std::io::Read;
    let (file, metadata) = open_private_object(dir, name, limit as u64)?;
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    // The observed length is already bounded. A single extra byte detects
    // growth without reading all the way to a caller's larger limit.
    file.take(metadata.len().saturating_add(1))
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 != metadata.len() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok((bytes, metadata))
}

#[cfg(feature = "keystore")]
pub(crate) fn map_versioned_object(
    dir: &File,
    name: &[u8],
    limit: usize,
) -> io::Result<(super::memory::file::ReadOnlyMap, std::fs::Metadata)> {
    let (file, metadata) = open_private_object(dir, name, limit as u64)?;
    // Empty objects are readable but cannot back a mapping.
    if metadata.len() == 0 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let after = file.metadata()?;
    same_version(&metadata, &after)?;
    let map = super::memory::file::ReadOnlyMap::new(file, metadata.len() as usize)?;
    Ok((map, metadata))
}

#[cfg(all(test, feature = "keystore"))]
thread_local! {
    pub(crate) static INTERRUPT_BEFORE_RENAME: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

// Install fully written bytes by rename relative to a private, pinned directory.
// A crash before rename leaves an unreferenced staging name.
pub(crate) fn publish(dir: &File, name: &[u8], bytes: &[u8], replace: bool) -> io::Result<u64> {
    use std::{io::Write, os::unix::fs::MetadataExt};
    let mut nonce = [0; 16];
    super::process::entropy(&mut nonce)?;
    let stage = format!("stage-{:032x}", u128::from_be_bytes(nonce)).into_bytes();
    let mut file = open(dir, &stage, false, true, true)?;
    let result = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        #[cfg(all(test, feature = "keystore"))]
        if INTERRUPT_BEFORE_RENAME.get() && name.starts_with(b"synthetic_password_") {
            eprintln!("keystore: interrupted after sync before protector publication");
            std::process::exit(42);
        }
        let ino = file.metadata()?.ino();
        rename(dir, &stage, dir, name, replace)?;
        dir.sync_all()?;
        Ok(ino)
    })();
    if result.is_err() {
        let _ = remove(dir, &stage);
    }
    result
}

/// A lock on an open directory, given back when dropped. The explicit unlock
/// keeps a duplicate that is alive for a moment during process creation from
/// extending it. The kernel gives it back when the process dies.
#[derive(Debug)]
pub(crate) struct Held(pub(crate) File);

impl Held {
    pub(crate) fn exclusive(file: File) -> io::Result<Self> {
        super::memory::file::lock_exclusive(file.as_fd())?;
        Ok(Self(file))
    }

    pub(crate) fn shared(file: File) -> io::Result<Self> {
        super::memory::file::lock_shared(file.as_fd())?;
        Ok(Self(file))
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        super::memory::file::unlock(self.0.as_fd());
    }
}

fn read_attribute(size: isize, mut value: Vec<u8>) -> io::Result<Option<Vec<u8>>> {
    match usize::try_from(size) {
        Ok(size) => {
            value.truncate(size);
            Ok(Some(value))
        }
        Err(_) => match io::Error::last_os_error() {
            error if error.raw_os_error() == Some(libc::ENOATTR) => Ok(None),
            error => Err(error),
        },
    }
}

/// Checks one metadata sample from an open directory. Callers retain the
/// descriptor and decide how a rejected owner, type or mode is reported.
pub(crate) fn is_private_directory(meta: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    // SAFETY: geteuid takes no arguments and transfers no ownership.
    meta.is_dir() && meta.mode() & 0o7777 == 0o700 && meta.uid() == unsafe { libc::geteuid() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        io::Read,
        os::unix::fs::{DirBuilderExt, MetadataExt},
    };

    #[test]
    fn directory_path_requires_directory_without_following_final_link() -> io::Result<()> {
        use std::os::unix::fs::symlink;

        let mut nonce = [0; 8];
        super::super::process::entropy(&mut nonce)?;
        let root = std::env::temp_dir().join(format!(
            "aether-open-directory-{:016x}",
            u64::from_ne_bytes(nonce)
        ));
        fs::DirBuilder::new().mode(0o700).create(&root)?;
        fs::create_dir(root.join("dir"))?;
        fs::write(root.join("file"), b"not a directory")?;
        symlink("dir", root.join("link"))?;
        fs::create_dir(root.join("dir/nested"))?;
        let file = open_directory_nofollow(root.join("dir"))?;
        assert!(file.metadata()?.is_dir());
        assert!(
            open_directory_nofollow(root.join("link/nested"))?
                .metadata()?
                .is_dir()
        );
        assert!(open_directory_nofollow(root.join("link")).is_err());
        assert_eq!(
            open_directory_nofollow(root.join("file"))
                .unwrap_err()
                .raw_os_error(),
            Some(libc::ENOTDIR)
        );
        assert_eq!(
            open_directory_nofollow(root.join("missing"))
                .unwrap_err()
                .kind(),
            io::ErrorKind::NotFound
        );
        // SAFETY: the descriptor is live and both fcntl operations only read flags.
        let (status, flags) = unsafe {
            (
                libc::fcntl(file.as_raw_fd(), libc::F_GETFL),
                libc::fcntl(file.as_raw_fd(), libc::F_GETFD),
            )
        };
        assert!(status >= 0 && flags >= 0);
        assert_eq!(status & libc::O_ACCMODE, libc::O_RDONLY);
        assert_eq!(status & libc::O_NONBLOCK, 0);
        assert_ne!(flags & libc::FD_CLOEXEC, 0);
        fs::remove_dir_all(root)
    }

    #[test]
    fn private_directory_requires_owner_only_and_directory_type() -> io::Result<()> {
        use std::os::unix::fs::PermissionsExt;

        let mut nonce = [0; 8];
        super::super::process::entropy(&mut nonce)?;
        let root = std::env::temp_dir().join(format!(
            "aether-directory-{:016x}",
            u64::from_ne_bytes(nonce)
        ));
        fs::DirBuilder::new().mode(0o700).create(&root)?;
        let directory = File::open(&root)?;
        let file = File::create_new(root.join("input"))?;
        file.set_permissions(fs::Permissions::from_mode(0o700))?;
        assert!(!is_private_directory(&file.metadata()?));
        for mode in [0o710, 0o701, 0o1700, 0o500, 0o700] {
            directory.set_permissions(fs::Permissions::from_mode(mode))?;
            let meta = directory.metadata()?;
            assert_eq!(meta.mode() & 0o7777, mode);
            assert_eq!(is_private_directory(&meta), mode == 0o700);
        }
        fs::remove_file(root.join("input"))?;
        fs::remove_dir(root)
    }

    #[test]
    fn snapshot_retains_verified_bytes_with_no_link_or_writer() {
        let mut nonce = [0; 8];
        super::super::process::entropy(&mut nonce).unwrap();
        let root = std::env::temp_dir().join(format!(
            "aether-snapshot-{:016x}",
            u64::from_ne_bytes(nonce)
        ));
        fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
        let directory = File::open(&root).unwrap();
        let mut input = b"signed fixture".to_vec();
        let mut file = readonly_snapshot(&directory, &input).unwrap();
        input.fill(0);
        assert_eq!(fs::read_dir(&root).unwrap().count(), 0);
        assert_eq!(file.metadata().unwrap().nlink(), 0);
        assert!(crate::platforms::unix_rights::read_only_regular(&file).unwrap());
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        assert_eq!(bytes, b"signed fixture");
        fs::remove_dir(root).unwrap();
    }

    #[test]
    fn path_open_preserves_read_flags_and_rejects_final_symlinks() -> io::Result<()> {
        use std::os::unix::fs::symlink;

        let mut nonce = [0; 8];
        super::super::process::entropy(&mut nonce)?;
        let root =
            std::env::temp_dir().join(format!("aether-path-{:016x}", u64::from_ne_bytes(nonce)));
        fs::DirBuilder::new().mode(0o700).create(&root)?;
        let path = root.join("input");
        fs::write(&path, b"fixture")?;
        symlink("input", root.join("link"))?;
        let mut file = open_read_nofollow_nonblock(&path)?;
        // SAFETY: file owns the live descriptor. Neither query takes a third argument.
        let (flags, descriptor) = unsafe {
            (
                libc::fcntl(file.as_raw_fd(), libc::F_GETFL),
                libc::fcntl(file.as_raw_fd(), libc::F_GETFD),
            )
        };
        assert!(flags >= 0 && descriptor >= 0);
        assert_eq!(flags & libc::O_ACCMODE, libc::O_RDONLY);
        assert_ne!(flags & libc::O_NONBLOCK, 0);
        assert_ne!(descriptor & libc::FD_CLOEXEC, 0);
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        assert_eq!(bytes, b"fixture");
        for (name, errno) in [("link", libc::ELOOP), ("missing", libc::ENOENT)] {
            let error = open_read_nofollow_nonblock(root.join(name)).unwrap_err();
            assert_eq!(error.raw_os_error(), Some(errno));
        }
        fs::remove_dir_all(root)
    }
}
