use super::{Descriptors, FileResource};
use crate::subsystems::linux::{PAGE_SIZE, Pending};
use std::{
    fs::{File, Metadata},
    os::unix::fs::FileExt,
    sync::Arc,
};

/// A pinned file that is checked when the guest first opens it.
#[derive(Clone)]
pub(in crate::subsystems::linux) struct Unverified {
    file: Arc<File>,
    digest: String,
    version: Arc<Metadata>,
}

impl Unverified {
    /// Reads the whole published object through the handle the guest will use.
    pub(in crate::subsystems::linux) fn check(&self) -> std::io::Result<bool> {
        struct Whole<'a>(&'a File, u64);
        impl std::io::Read for Whole<'_> {
            fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
                let count = self.0.read_at(out, self.1)?;
                self.1 += count as u64;
                Ok(count)
            }
        }
        let size = self.version.len();
        let matches = crate::shared::algorithms::digest::sha256_matches_any(
            Whole(&self.file, 0),
            size..=size,
            &[&self.digest],
        )?;
        crate::platforms::private_files::same_version(&self.version, &self.file.metadata()?)?;
        Ok(matches)
    }
}

pub(super) fn absolute(path: &[u8]) -> bool {
    path.first() == Some(&b'/')
        && !path[1..]
            .split(|&b| b == b'/')
            .any(|part| matches!(part, b"" | b"." | b"..") || part.contains(&0))
}

impl Descriptors {
    pub(in crate::subsystems::linux) fn publish_filesystem(
        &mut self,
        path: &[u8],
        stat: [u8; 120],
    ) -> std::io::Result<()> {
        if !self.exports.contains_key(path) {
            return Err(std::io::Error::other("filesystem sem recurso publicado"));
        }
        self.filesystems.insert(path.to_vec(), stat);
        Ok(())
    }

    pub(in crate::subsystems::linux) fn filesystem_by_path(
        &self,
        path: &[u8],
    ) -> Result<Option<[u8; 120]>, Pending> {
        let canonical = self.aliases.get(path).map_or(path, Vec::as_slice);
        if !self.exports.contains_key(canonical) {
            return Ok(None);
        }
        self.filesystems
            .get(canonical)
            .copied()
            .map(Some)
            .ok_or(Pending("filesystem sem metadados de referência"))
    }

    pub(in crate::subsystems::linux) fn publish(
        &mut self,
        path: &[u8],
        file: File,
        owner: Option<(u32, u32)>,
    ) -> std::io::Result<()> {
        let metadata = file.metadata()?;
        self.publish_metadata(path, file, owner, &metadata)?;
        Ok(())
    }

    // Both callers move the very file they inspected. Only the immutable
    // file type is reused. Version and content checks stay with the opener.
    fn publish_metadata(
        &mut self,
        path: &[u8],
        file: File,
        owner: Option<(u32, u32)>,
        metadata: &Metadata,
    ) -> std::io::Result<&mut FileResource> {
        use std::collections::btree_map::Entry;
        let invalid = || {
            std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "exportação de arquivo inválida",
            )
        };
        if !absolute(path)
            || self.aliases.contains_key(path)
            || !(metadata.is_file() || metadata.is_dir())
        {
            return Err(invalid());
        }
        let Entry::Vacant(entry) = self.exports.entry(path.to_vec()) else {
            return Err(invalid());
        };
        Ok(entry.insert(FileResource {
            file: Arc::new(file),
            owner,
            observed_inode: None,
            system_mode: None,
            private_mode: None,
            sealed: None,
            transferable: false,
            volume: None,
        }))
    }

    pub(in crate::subsystems::linux) fn grant_platform_framework(
        &mut self,
        directory: File,
        source: File,
        expected: &str,
        reuse_metadata: bool,
        volume: [u8; 120],
    ) -> std::io::Result<()> {
        use std::io::ErrorKind;
        use crate::core::contracts::guest_files::FRAMEWORK_RES_APK as APK;
        const DIGESTS: [&str; 3] = [
            // Exact APK from the locked image, independently verified with apksigner.
            "301aa36a99e84c1c9e18f3c4bb460a4d45a275472796d3746a8f2778db9dd746",
            // The r1 platform package of the AOSP profile, signed by its local authority.
            "1facfaf91ee8d4653309139c0f8751b1076232f17123a11faebc842e8f2a16cb",
            // Same r1 authority, headless product without WallpaperManagerService.
            "3e20b77d0299136c6a02f6877f32ff57c4483bc7954abcccf2c1dea006c19a5d",
        ];
        let parent = super::directory::SYSTEM_FRAMEWORK;
        let domain = self
            .binder_domain()
            .filter(|d| d.is_system_server())
            .ok_or(ErrorKind::PermissionDenied)?;
        if self.has_path(parent) || self.has_path(APK) || self.framework_scan || volume[80] & 1 == 0
        {
            return Err(ErrorKind::PermissionDenied.into());
        }
        let read = (1 << 1) | (1 << 4) | (1 << 18);
        domain.require_initial_access("u:object_r:system_file:s0", 8, read | (1 << 28))?;
        domain.require_initial_access("u:object_r:system_file:s0", 6, read | (1 << 10))?;
        if !DIGESTS.contains(&expected) {
            return Err(ErrorKind::InvalidData.into());
        }
        let archive = framework_snapshot(
            &directory,
            source,
            expected,
            reuse_metadata && expected == DIGESTS[2],
        )?;
        self.publish(parent, directory, Some((0, 0)))?;
        self.publish(APK, archive, Some((0, 0)))?;
        self.exports
            .get_mut(parent)
            .expect("published framework")
            .system_mode = Some(0o40755);
        self.exports
            .get_mut(APK)
            .expect("published platform APK")
            .system_mode = Some(0o100644);
        self.filesystems.insert(parent.to_vec(), volume);
        self.filesystems.insert(APK.to_vec(), volume);
        self.framework_scan = true;
        super::super::scan_io::enable();
        Ok(())
    }

    /// A node of an immutable system image, such as a verified APEX payload,
    /// with the owner and permission bits the image records. The handle must be
    /// a read-only regular file or a directory; setuid, setgid and sticky bits
    /// are refused, so the guest never sees a privilege the image could not grant.
    pub(in crate::subsystems::linux) fn publish_system(
        &mut self,
        path: &[u8],
        file: File,
        owner: (u32, u32),
        mode: u32,
    ) -> std::io::Result<()> {
        use std::io::ErrorKind;
        if path.starts_with(b"/apex/com.android.appsearch/lib64/") {
            let domain = self
                .binder_domain()
                .filter(|d| d.is_system_server())
                .ok_or(ErrorKind::PermissionDenied)?;
            // The pinned AppSearch payload labels its libraries system_file.
            // Class 6, read, getattr, map, execute and open.
            let load = (1 << 1) | (1 << 4) | (1 << 10) | (1 << 14) | (1 << 18);
            domain.require_initial_access("u:object_r:system_file:s0", 6, load)?;
        }
        let metadata = file.metadata()?;
        let kind = if metadata.is_dir() {
            0o40000
        } else if crate::platforms::unix_rights::read_only_regular(&file)? {
            0o100000
        } else {
            return Err(ErrorKind::PermissionDenied.into());
        };
        if mode & !0o777 != 0 {
            return Err(ErrorKind::PermissionDenied.into());
        }
        self.publish_metadata(path, file, Some(owner), &metadata)?
            .system_mode = Some(kind | mode);
        Ok(())
    }

    /// `publish_system` for a pinned regular file that many processes never open.
    /// Its size is checked now, and its content before the first guest open.
    pub(in crate::subsystems::linux) fn publish_system_unverified(
        &mut self,
        path: &[u8],
        file: File,
        digest: &str,
        size: u64,
    ) -> std::io::Result<()> {
        let version = file.metadata()?;
        if !version.is_file() || version.len() != size {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        self.publish_system(path, file, (0, 0), 0o644)?;
        let pending = Unverified {
            file: self.exports[path].file.clone(),
            digest: digest.to_owned(),
            version: Arc::new(version),
        };
        self.unverified.insert(path.to_vec(), pending);
        Ok(())
    }

    pub(in crate::subsystems::linux) fn unverified(&self, path: &[u8]) -> Option<Unverified> {
        let canonical = self.aliases.get(path).map_or(path, Vec::as_slice);
        self.unverified.get(canonical).cloned()
    }

    pub(in crate::subsystems::linux) fn verified(&mut self, path: &[u8]) {
        let canonical = self.aliases.get(path).map_or(path, Vec::as_slice);
        self.unverified.remove(canonical);
    }

    /// Lets the admitted SystemServer list the directories of the published
    /// system images, under the original policy for system_file directories.
    /// A listing names only nodes exported to this session.
    pub(in crate::subsystems::linux) fn grant_image_listing(&mut self) -> std::io::Result<()> {
        use std::io::ErrorKind;
        let domain = self
            .binder_domain()
            .filter(|d| d.is_system_server())
            .ok_or(ErrorKind::PermissionDenied)?;
        // selinuxfs dir class 8: read=2, getattr=5, open=19 and search=29.
        let required = (1 << 1) | (1 << 4) | (1 << 18) | (1 << 28);
        domain.require_initial_access("u:object_r:system_file:s0", 8, required)?;
        if self.has_path(b"/apex/com.android.tethering/lib64") {
            // r1 tethering-file_contexts labels the libraries (not their parent)
            // system_lib_file. File class 6: read, getattr, map, execute, open.
            let load = (1 << 1) | (1 << 4) | (1 << 10) | (1 << 14) | (1 << 18);
            domain.require_initial_access("u:object_r:system_lib_file:s0", 6, load)?;
        }
        self.image_listing = true;
        Ok(())
    }

    pub(in crate::subsystems::linux) fn publish_observed(
        &mut self,
        path: &[u8],
        file: File,
    ) -> std::io::Result<()> {
        use std::os::unix::fs::MetadataExt;
        let stat = file.metadata()?;
        if !stat.is_file()
            || stat.nlink() != 1
            || stat.mode() & 0o077 != 0
            || !crate::platforms::unix_rights::read_only_regular(&file)?
        {
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
        self.publish(path, file, None)?;
        self.exports
            .get_mut(path)
            .expect("exported under chosen path")
            .observed_inode = Some((stat.dev(), stat.ino()));
        Ok(())
    }

    pub(in crate::subsystems::linux) fn has_path(&self, path: &[u8]) -> bool {
        self.exports.contains_key(path) || self.aliases.contains_key(path)
    }

    // Byte order groups every child at or after "path/". Starting at the
    // bare path instead could stop at a sibling such as "path-1".
    pub(super) fn has_descendant(&self, path: &[u8]) -> bool {
        use std::ops::Bound::{Included, Unbounded};
        if self.exports.is_empty() && self.aliases.is_empty() {
            return false;
        }
        let prefix = [path, b"/"].concat();
        let bounds = (Included(prefix.as_slice()), Unbounded);
        self.exports
            .range::<[u8], _>(bounds)
            .next()
            .is_some_and(|(key, _)| key.starts_with(&prefix))
            || self.aliases
                .range::<[u8], _>(bounds)
                .next()
                .is_some_and(|(key, _)| key.starts_with(&prefix))
    }

    pub(in crate::subsystems::linux) fn alias(
        &mut self,
        path: &[u8],
        target: &[u8],
    ) -> std::io::Result<()> {
        if !absolute(path) || self.has_path(path) || !self.exports.contains_key(target) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "alias fora do namespace",
            ));
        }
        self.aliases.insert(path.to_vec(), target.to_vec());
        Ok(())
    }

    pub(in crate::subsystems::linux) fn by_path(&self, path: &[u8]) -> Option<&FileResource> {
        let canonical = self.aliases.get(path).map_or(path, Vec::as_slice);
        self.exports.get(canonical)
    }

    pub(in crate::subsystems::linux) fn link(&self, path: &[u8]) -> Option<&[u8]> {
        if let Some(number) = path.strip_prefix(b"/proc/self/fd/") {
            let number = std::str::from_utf8(number).ok()?.parse::<i32>().ok()?;
            return self.opened.get(&number).map(|d| d.name.as_slice());
        }
        self.aliases.get(path).map(Vec::as_slice)
    }

    pub(in crate::subsystems::linux) fn publish_relro(
        &mut self,
        path: &[u8],
        span: std::ops::Range<u64>,
    ) -> std::io::Result<()> {
        let page = PAGE_SIZE as u64;
        if !self.exports.contains_key(path)
            || span.is_empty()
            || span.start % page != 0
            || span.end % page != 0
        {
            return Err(std::io::Error::other("RELRO de arquivo inválido"));
        }
        self.relro.insert(path.to_vec(), span);
        Ok(())
    }
}

/// Verify the private inode that the guest will read. The selected product
/// digest must also belong to the platform allowlist in the caller.
fn framework_snapshot(
    directory: &File,
    source: File,
    expected: &str,
    reuse_metadata: bool,
) -> std::io::Result<File> {
    use crate::platforms::{private_files, process, unix_rights};
    use std::io::{ErrorKind, Read, Seek};
    use std::os::unix::fs::MetadataExt;
    const LIMIT: u64 = crate::core::contracts::bytes::mebibytes(64);
    let info = source.metadata()?;
    // SAFETY: geteuid reads the current effective uid without arguments.
    if directory.metadata()?.uid() != unsafe { libc::geteuid() }
        || !unix_rights::read_only_regular(&source)?
        || info.len() > LIMIT
        || info.nlink() != 1
    {
        return Err(ErrorKind::InvalidData.into());
    }
    if reuse_metadata {
        let mut nonce = [0; 16];
        process::entropy(&mut nonce)?;
        let name = format!("aether-{:032x}", u128::from_ne_bytes(nonce));
        match private_files::readonly_clone(directory, &source, &name) {
            Ok(mut file) => {
                use sha2::{Digest, Sha256};
                let mut digest = Sha256::new();
                if file.metadata()?.len() != info.len() || !unix_rights::read_only_regular(&file)? {
                    return Err(ErrorKind::InvalidData.into());
                }
                let mut chunk = vec![0; crate::core::contracts::bytes::kibibytes(256) as usize];
                let mut remaining = info.len() as usize;
                while remaining > 0 {
                    let length = remaining.min(chunk.len());
                    file.read_exact(&mut chunk[..length])?;
                    digest.update(&chunk[..length]);
                    remaining -= length;
                }
                if crate::shared::algorithms::digest::digest_hex(&digest.finalize()) != expected {
                    return Err(ErrorKind::InvalidData.into());
                }
                file.rewind()?;
                return Ok(file);
            }
            Err(error)
                if matches!(
                    error.kind(),
                    ErrorKind::Unsupported | ErrorKind::CrossesDevices
                ) => {}
            Err(error) => return Err(error),
        }
    }
    // Cold or unverified parser metadata uses a freshly dated snapshot.
    let mut bytes = Vec::with_capacity(info.len() as usize);
    source.take(LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 != info.len()
        || crate::shared::algorithms::digest::sha256_hex(&bytes) != expected
    {
        return Err(ErrorKind::InvalidData.into());
    }
    private_files::readonly_snapshot(directory, &bytes)
}

#[cfg(test)]
mod framework_tests {
    use super::*;
    use std::{
        fs,
        io::Read,
        os::unix::fs::{DirBuilderExt, MetadataExt},
    };

    #[test]
    fn framework_is_private_and_exact_across_source_replacement() -> std::io::Result<()> {
        let mut nonce = [0; 8];
        crate::platforms::process::entropy(&mut nonce)?;
        let root = std::env::temp_dir().join(format!(
            "aether-framework-{:016x}",
            u64::from_ne_bytes(nonce)
        ));
        fs::DirBuilder::new().mode(0o700).create(&root)?;
        let directory = File::open(&root)?;
        let path = root.join("test.apk");
        let digest = crate::shared::algorithms::digest::sha256_hex(b"verified");
        for reuse in [false, true] {
            fs::write(&path, b"verified")?;
            let mut private = framework_snapshot(&directory, File::open(&path)?, &digest, reuse)?;
            fs::write(&path, b"changed")?;
            assert!(framework_snapshot(&directory, File::open(&path)?, &digest, reuse).is_err());
            assert_eq!(private.metadata()?.nlink(), 0);
            assert!(crate::platforms::unix_rights::read_only_regular(&private)?);
            let mut content = Vec::new();
            private.read_to_end(&mut content)?;
            assert_eq!(content, b"verified");
            assert_eq!(fs::read_dir(&root)?.count(), 1);
        }
        let writable = File::options().write(true).open(&path)?;
        assert!(framework_snapshot(&directory, writable, &digest, true).is_err());
        fs::remove_file(path)?;
        fs::remove_dir(root)
    }
}

#[cfg(test)]
mod unverified_tests {
    use super::*;
    use crate::subsystems::linux::descriptors::O_PATH;
    use std::fs;

    #[test]
    fn a_pinned_file_opens_only_after_its_own_content_matches() -> std::io::Result<()> {
        let mut nonce = [0; 8];
        crate::platforms::process::entropy(&mut nonce)?;
        let host =
            std::env::temp_dir().join(format!("aether-font-{:x}", u64::from_ne_bytes(nonce)));
        let guest = b"/system/fonts/Own.ttf";
        let digest = crate::shared::algorithms::digest::sha256_hex(b"own font");
        let publish = |size| -> std::io::Result<Descriptors> {
            let mut files = Descriptors::new();
            files.publish_system_unverified(guest, File::open(&host)?, &digest, size)?;
            files.alias(b"/fonts/Link.ttf", guest)?;
            Ok(files)
        };
        fs::write(&host, b"own font")?;
        assert!(publish(7).is_err() && publish(9).is_err());
        let mut files = publish(8)?;
        // Its size is visible, its content is not, by any name or by O_PATH.
        assert_eq!(files.by_path(guest).unwrap().file.metadata()?.len(), 8);
        for path in [guest.as_slice(), b"/fonts/Link.ttf"] {
            assert_eq!(files.open(path, 0), Ok(-5));
            assert_eq!(files.open(path, O_PATH), Ok(-5));
        }
        assert!(files.unverified(b"/fonts/Link.ttf").unwrap().check()?);
        files.verified(b"/fonts/Link.ttf");
        assert!(files.unverified(guest).is_none());
        assert!(files.open(guest, 0).unwrap() > 2);

        fs::write(&host, b"bad font")?;
        let mut files = publish(8)?;
        assert!(!files.unverified(guest).unwrap().check()?);
        assert_eq!(files.open(guest, 0), Ok(-5));
        // The right bytes written after the publication are another version.
        std::thread::sleep(std::time::Duration::from_millis(5));
        fs::write(&host, b"own font")?;
        assert!(files.unverified(guest).unwrap().check().is_err());
        fs::remove_file(host)
    }
}
