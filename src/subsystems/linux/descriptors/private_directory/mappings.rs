//! Keep names, descriptors and notifications consistent under exclusive table access.

use super::*;

impl Descriptors {
    pub(in crate::subsystems::linux) fn private_remove(
        &mut self,
        path: &[u8],
    ) -> Result<i64, crate::linux::Pending> {
        // StagingManager unlinks its last failure record even on directory
        // sessions without a metadata partition. Resolve absence from the
        // guest namespace only. A projected tree still needs a removal grant.
        if path.starts_with(b"/metadata/")
            && super::super::exports::absolute(path)
            && self.has_data_volume()
            && !self.has_path(b"/metadata")
            && !self.has_descendant(b"/metadata")
        {
            return Ok(-2);
        }
        let (parent, name) = self.private_child(path).ok_or(crate::linux::Pending(
            "unlinkat fora do diretório concedido",
        ))?;
        if !super::super::exports::absolute(path) {
            return Ok(-13);
        }
        if !self.exports.contains_key(path) {
            return Ok(-2);
        }
        if let Err(e) = crate::platforms::private_files::remove(&self.exports[parent].file, name) {
            return Ok(errno(e));
        }
        // The guest namespace changes immediately. Preserve the authenticated
        // recovery copy across a crash until its new primary is sealed.
        let pending_replacement =
            super::super::protected::recovered_by(path).is_some_and(|primary| {
                self.exports[path].is_sealed()
                    && self.exports.get(primary).is_some_and(|f| !f.is_sealed())
            });
        if self.record_path(path)
            && !pending_replacement
            && self
                .integrity
                .as_mut()
                .expect("record authority")
                .change_name(path, None)
                .is_err()
        {
            return Err(crate::linux::Pending(
                "falha ao persistir remoção protegida",
            ));
        }
        self.notify_parent(path, crate::linux::inotify::DELETE, 0);
        self.exports.remove(path);
        self.private_directories
            .get_mut(parent)
            .unwrap()
            .entries
            .remove(name);
        Ok(0)
    }

    pub(in crate::subsystems::linux) fn private_rename(
        &mut self,
        old: &[u8],
        new: &[u8],
        replace: bool,
    ) -> Result<i64, crate::linux::Pending> {
        let Some((from, old_name)) = self.private_child(old) else {
            return Err(crate::linux::Pending("rename sem origem concedida"));
        };
        let Some((to, new_name)) = self.private_child(new) else {
            return Err(crate::linux::Pending("rename sem destino concedido"));
        };
        if !super::super::exports::absolute(old) || !super::super::exports::absolute(new) {
            return Ok(-13);
        }
        if new_name.len() > 255 {
            return Ok(-36);
        }
        if !self.exports.contains_key(old) {
            return Ok(-2);
        }
        // A non-replacing move must reject a collision before checking the
        // grants. With replacement, defer the lookup until both grants pass.
        if !replace && self.exports.contains_key(new) {
            return Ok(-17);
        }
        if from != to
            && (self.private_directories[from].allowed.is_some()
                || self.private_directories[to].allowed.is_some())
        {
            return Ok(-13);
        }
        // The authority only ever names files that the next session restores.
        let record = self.record_path(old);
        if record != self.record_path(new) {
            return Ok(-13);
        }
        // When replacement is forbidden the earlier check proved absence.
        // The projection cannot change under this exclusive borrow.
        let replacing = replace && self.exports.contains_key(new);
        if from != to && !replacing && self.private_directories[to].entries.len() >= 1024 {
            return Ok(-28);
        }
        if let Err(e) = crate::platforms::private_files::rename(
            &self.exports[from].file,
            old_name,
            &self.exports[to].file,
            new_name,
            replacing,
        ) {
            return Ok(errno(e));
        }
        if old == new {
            return Ok(0);
        }
        if record
            && self
                .integrity
                .as_mut()
                .expect("record authority")
                .change_name(old, Some(new))
                .is_err()
        {
            return Err(crate::linux::Pending(
                "falha ao persistir renomeação protegida",
            ));
        }
        let file = self.exports.remove(old).unwrap();
        let key = file.observed_inode;
        self.exports.insert(new.to_vec(), file);
        self.private_directories
            .get_mut(from)
            .unwrap()
            .entries
            .remove(old_name);
        self.private_directories
            .get_mut(to)
            .unwrap()
            .entries
            .insert(new_name.to_vec());
        for desc in self.opened.values_mut() {
            if desc.name == old
                && matches!(&desc.content,super::super::Content::File(f) if f.observed_inode == key)
            {
                desc.name = new.to_vec();
            }
        }
        self.move_cookie = self.move_cookie.wrapping_add(1).max(1);
        self.notify_parent(old, crate::linux::inotify::MOVED_FROM, self.move_cookie);
        self.notify_parent(new, crate::linux::inotify::MOVED_TO, self.move_cookie);
        Ok(0)
    }

    pub(in crate::subsystems::linux) fn sync_private_file(
        &self,
        fd: i32,
    ) -> Result<i64, crate::linux::Pending> {
        let Some(desc) = self.opened.get(&fd) else {
            return Ok(-9);
        };
        if desc.status_flags & super::super::O_PATH != 0 {
            return Ok(-9);
        }
        if let Some(outcome) = self.volume_sync(fd) {
            return Ok(outcome);
        }
        let super::super::Content::File(resource) = &desc.content else {
            return Ok(-22);
        };
        if !resource.private_regular()
            && !owned_cache_dir(self.guest_uid(), resource)
            && self.writable_document(fd).is_none()
        {
            return Err(crate::linux::Pending("fsync fora do arquivo privado"));
        }
        Ok(resource.file.sync_all().map_or_else(errno, |()| 0))
    }

    pub(in crate::subsystems::linux) fn private_write(&mut self, fd: i32, bytes: &[u8]) -> i64 {
        use std::io::{Seek, Write};
        if let Some(outcome) = self.volume_write(fd, bytes, None) {
            return outcome;
        }
        let Some(desc) = self.opened.get_mut(&fd) else {
            return -9;
        };
        let super::super::Content::File(f) = &desc.content else {
            return -9;
        };
        if !f.private_regular() || f.sealed.is_some() || desc.status_flags & 3 == 0 {
            return -9;
        }
        // Bound session storage before growing a file through this interface.
        const MAX_FILE_SIZE: u64 = crate::core::contracts::bytes::mebibytes(1);
        let Ok(at) = (&*f.file).stream_position() else {
            return -5;
        };
        if at.saturating_add(bytes.len() as u64) > MAX_FILE_SIZE {
            return -27;
        }
        match (&*f.file).write(bytes) {
            Ok(n) => {
                if n != 0 {
                    self.notify_file(&self.opened[&fd], crate::linux::inotify::MODIFY);
                }
                n as i64
            }
            Err(e) => errno(e),
        }
    }
}
