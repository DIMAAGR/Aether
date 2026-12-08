use super::{Descriptors, FileResource};
use crate::subsystems::linux::{PAGE_SIZE, Pending};
use std::{fs::File, sync::Arc};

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
        if !absolute(path) || self.has_path(path) || !(metadata.is_file() || metadata.is_dir()) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "exportação de arquivo inválida",
            ));
        }
        self.exports.insert(
            path.to_vec(),
            FileResource {
                file: Arc::new(file),
                owner,
                observed_inode: None,
                private_mode: None,
                sealed: None,
                transferable: false,
            },
        );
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
