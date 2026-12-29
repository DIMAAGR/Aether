//! Preserve identity, authorization and event order across namespace changes.

use super::*;

impl Volume {
    /// May the caller put an inode under a name here, or take one away?
    pub(super) fn change(&self, parent: &Directory, access: u32) -> Outcome<()> {
        self.permit(&parent.identity, 3)?;
        self.require(&parent.identity.label, DIRECTORY, WRITE | access)
    }

    /// Only the owner takes a name away from a sticky directory.
    fn release(&self, parent: &Directory, found: &Found) -> Outcome<()> {
        self.change(parent, REMOVE_NAME)?;
        if parent.identity.mode & STICKY != 0
            && ![parent.identity.uid, found.identity.uid].contains(&self.credentials.uid)
        {
            return Err(EPERM);
        }
        Ok(())
    }

    /// The identity of a new inode. SELinux keeps the type of the directory
    /// and takes the level of the process.
    /// The kernel asks about the label that the type transition gives, which
    /// carries the level of the process, and not about the one that a mount
    /// such as FUSE then shows.
    pub(super) fn may_create(&self, identity: &Identity, class: u16) -> Outcome<()> {
        if self.shared.is_some() {
            return self.require(
                &shared::created_label(&self.credentials.level),
                class,
                CREATE,
            );
        }
        self.require(&identity.label, class, CREATE)
    }

    pub(super) fn newborn(&self, parent: &Directory, mode: u32, directory: bool) -> Identity {
        if self.shared.is_some() {
            return shared::identity(directory);
        }
        let inherited = parent.identity.mode & SETGID;
        let credentials = &self.credentials;
        let kind = parent.identity.label.splitn(4, ':').take(3);
        Identity {
            uid: credentials.uid,
            gid: if inherited != 0 {
                parent.identity.gid
            } else {
                credentials.uid
            },
            mode: (mode & !UMASK & 0o1777) | if directory { inherited } else { 0 },
            label: kind
                .chain([credentials.level.as_str()])
                .collect::<Vec<_>>()
                .join(":"),
        }
    }

    // UserDataPreparer uses a create-only inode attribute, independently
    // of the user id in the path. Never expose arbitrary Darwin attributes.
    fn user_serial(&self, path: &[u8], create: Option<&[u8]>) -> Outcome<Vec<u8>> {
        const SERIAL: &std::ffi::CStr = c"aether.android.user.serial";
        let (parent, name) = self.parent(path)?;
        let file = private_files::open_directory(&parent.file, &name).map_err(host)?;
        let identity = Identity::of(&file).map_err(host)?;
        if let Some(value) = create {
            self.permit(&identity, 2)?;
            self.may_set_attributes(&identity, DIRECTORY)?;
            private_files::create_attribute(&file, SERIAL, value).map_err(host)?;
            Ok(Vec::new())
        } else {
            self.permit(&identity, 4)?;
            self.require(&identity.label, DIRECTORY, GETATTR)?;
            private_files::attribute(&file, SERIAL)
                .map_err(host)?
                .ok_or(-61) // ENODATA
        }
    }

    fn set_times(&self, path: &[u8], times: std::fs::FileTimes) -> Outcome<i64> {
        let (parent, name) = self.parent(path)?;
        let found = self.find(&parent, &name)?;
        let expected = &found.entry.metadata;
        // JobStore timestamps its directory after committing split job files.
        if path == b"/data/system/job" && !expected.is_dir() {
            return Err(ENOTDIR);
        }
        let file = if expected.is_dir() {
            private_files::open_directory(&parent.file, &name).map_err(host)?
        } else {
            if !expected.is_file() || expected.nlink() != 1 {
                return Err(EACCES);
            }
            private_files::open(&parent.file, &name, true, false, false).map_err(host)?
        };
        // Pin the exact inode before authorizing and updating its metadata.
        if inode(&file)? != (expected.dev(), expected.ino()) {
            return Err(EACCES);
        }
        self.beyond_passage(path)?;
        self.may_set_attributes(&self.identity(&file)?, found.class())?;
        file.set_times(times).map_err(host)?;
        Ok(0)
    }

    fn set_mode(&self, path: &[u8], mode: u32) -> Outcome<i64> {
        let (parent, name) = self.parent(path)?;
        let mut found = self.find(&parent, &name)?;
        if self.shared.is_some() {
            // r1 answers and changes nothing.
            return Ok(0);
        }
        self.may_set_attributes(&found.identity, found.class())?;
        found.identity.mode = mode & 0o7777;
        found.identity.record_entry(&found.entry).map_err(host)?;
        Ok(0)
    }

    pub(super) fn shown_label(&self, identity: &Identity) -> Option<Vec<u8>> {
        (self.shared.is_none()).then(|| [identity.label.as_bytes(), b"\0"].concat())
    }

    fn may_set_attributes(&self, identity: &Identity, class: u16) -> Outcome<()> {
        if identity.uid != self.credentials.uid && self.shared.is_none() {
            return Err(EPERM);
        }
        self.require(&identity.label, class, SETATTR)
    }

    fn remove(&self, path: &[u8], directory: bool) -> Outcome<i64> {
        let (parent, name) = self.parent(path)?;
        let found = self.find(&parent, &name)?;
        self.beyond_passage(path)?;
        self.release(&parent, &found)?;
        match (found.is_directory(), directory) {
            (true, true) => {
                self.require(&found.identity.label, DIRECTORY, RMDIR)?;
                private_files::remove_directory(&parent.file, &name).map_err(host)?;
            }
            (false, false) => {
                self.require(&found.identity.label, FILE, UNLINK)?;
                private_files::remove(&parent.file, &name).map_err(host)?;
            }
            (true, false) => return Err(EISDIR),
            (false, true) => return Err(ENOTDIR),
        }
        Ok(0)
    }

    /// Move a name. The answer is the inode that moved.
    fn rename(&self, old: &[u8], new: &[u8], replace: bool) -> Outcome<(u64, u64)> {
        let (from, old_name) = self.parent(old)?;
        let (to, new_name) = self.parent(new)?;
        self.beyond_passage(old)?;
        self.beyond_passage(new)?;
        let found = self.find(&from, &old_name)?;
        let moved = (found.entry.metadata.dev(), found.entry.metadata.ino());
        self.release(&from, &found)?;
        let same_parent = inode(&from.file)? == inode(&to.file)?;
        let reparent = if found.is_directory() && !same_parent {
            REPARENT
        } else {
            0
        };
        self.require(&found.identity.label, found.class(), RENAME | reparent)?;
        match self.find(&to, &new_name) {
            Err(ENOENT) => self.change(&to, ADD_NAME)?,
            Err(errno) => return Err(errno),
            Ok(_) if !replace => return Err(EEXIST),
            Ok(target) => {
                self.release(&to, &target)?;
                match (found.is_directory(), target.is_directory()) {
                    (true, false) => return Err(ENOTDIR),
                    (false, true) => return Err(EISDIR),
                    (true, true) => self.require(&target.identity.label, DIRECTORY, RMDIR)?,
                    (false, false) => self.require(&target.identity.label, FILE, UNLINK)?,
                }
            }
        }
        private_files::rename(&from.file, &old_name, &to.file, &new_name, replace).map_err(host)?;
        Ok(moved)
    }
}

impl Descriptors {
    pub(super) fn watched(&self) -> bool {
        (self.opened.values())
            .any(|fd| matches!(&fd.content, Content::Observer(observer) if observer.watching()))
    }

    pub(super) fn volume_key(&self, path: &[u8]) -> Option<((u64, u64), u32)> {
        let metadata = self.volume_status(path).ok()??.ok()?.metadata;
        let kind = if metadata.is_dir() { inotify::ISDIR } else { 0 };
        Some(((metadata.dev(), metadata.ino()), kind))
    }

    /// Tell who watches the directory of `path` what happened to that name.
    pub(super) fn volume_notify_parent(&self, path: &[u8], mask: u32, cookie: u32) {
        let path = path.strip_suffix(b"/").unwrap_or(path);
        let Some(slash) = path.iter().rposition(|&byte| byte == b'/') else {
            return;
        };
        if let Some((parent, _)) = self.volume_key(&path[..slash]) {
            self.notify_observers(parent, mask, &path[slash + 1..], cookie);
        }
    }

    /// The same for an open file, while the name is still its own or, as on
    /// Linux, after the file lost it.
    pub(in super::super) fn volume_notify_name(
        &self,
        path: &[u8],
        file: &FileResource,
        key: (u64, u64),
        mask: u32,
    ) {
        if self.watched()
            && (self.volume_key(path).is_some_and(|(now, _)| now == key) || file.unlinked())
        {
            self.volume_notify_parent(path, mask, 0);
        }
    }

    /// A removed file ends its watches when nobody has it open any more.
    pub(in super::super) fn volume_closed(&self, descriptor: &Descriptor) {
        if let Content::File(resource) = &descriptor.content
            && resource.in_volume()
            && self.watched()
            && resource.unlinked()
            && let Some(key) = resource.observed_inode
        {
            self.volume_forget(key);
        }
    }

    /// The directory of a watch that others may also change.
    pub(in crate::subsystems::linux) fn volume_followed(&self, path: &[u8]) -> Option<File> {
        let volume = self.volume_at(path).ok()??;
        volume.shared.as_ref()?;
        volume.open(path, O_DIRECTORY, 0).ok()
    }

    /// The name of this file is gone.
    fn volume_unlinked(&self, key: (u64, u64), kind: u32) {
        if kind == 0 {
            self.notify_observers(key, inotify::ATTRIB, &[], 0);
        }
        self.volume_forget(key);
    }

    fn volume_forget(&self, key: (u64, u64)) {
        if (self.opened.values()).any(|fd| {
            matches!(&fd.content, Content::File(file)
                if file.in_volume() && file.observed_inode == Some(key))
        }) {
            return;
        }
        for descriptor in self.opened.values() {
            if let Content::Observer(observer) = &descriptor.content {
                observer.forget(key);
            }
        }
    }

    fn volume_attributes_changed(&self, path: &[u8]) {
        if self.watched()
            && let Some((key, kind)) = self.volume_key(path)
        {
            self.volume_notify_parent(path, inotify::ATTRIB | kind, 0);
            self.notify_observers(key, inotify::ATTRIB | kind, &[], 0);
        }
    }

    pub(in crate::subsystems::linux) fn volume_user_serial(
        &self,
        path: &[u8],
        create: Option<&[u8]>,
    ) -> Result<Outcome<Vec<u8>>, Pending> {
        if !matches!(
            path,
            b"/data/user/0"
                | b"/data/user_de/0"
                | b"/data/system_de/0"
                | b"/data/system_ce/0"
                | b"/data/misc_ce/0"
        ) {
            return Err(Pending("user.serial fora dos diretórios do usuário"));
        }
        let volume = self
            .volume_at(path)?
            .ok_or(Pending("user.serial sem volume autorizado"))?;
        Ok(volume.user_serial(path, create))
    }

    pub(in crate::subsystems::linux) fn volume_set_times(
        &self,
        path: &[u8],
        times: std::fs::FileTimes,
    ) -> Result<i64, Pending> {
        let volume = self
            .volume_at(path)?
            .ok_or(Pending("utimensat sem volume autorizado"))?;
        // An app sets the times of any file of its own.
        if volume.scope.is_none()
            && volume.shared.is_none()
            && !matches!(path, b"/data/system/last-fstrim" | b"/data/system/job")
        {
            return Err(Pending(
                "utimensat fora dos registros de manutenção e JobStore",
            ));
        }
        let outcome = settle(volume.set_times(path, times));
        if outcome == 0 {
            self.volume_attributes_changed(path);
        }
        Ok(outcome)
    }

    /// futimens of an open file of the volume.
    pub(in crate::subsystems::linux) fn volume_set_open_times(
        &self,
        fd: i32,
        times: std::fs::FileTimes,
    ) -> Option<i64> {
        let resource = match self.volume_file(fd, false)? {
            Ok(resource) => resource,
            Err(errno) => return Some(errno),
        };
        let change = || {
            let class = if resource.private_regular() {
                FILE
            } else {
                DIRECTORY
            };
            let volume = self.volume_of(resource).ok_or(EIO)?;
            volume.may_set_attributes(&volume.identity(&resource.file)?, class)?;
            resource.file.set_times(times).map_err(host)?;
            self.notify_file(&self.opened[&fd], inotify::ATTRIB);
            Ok(0)
        };
        Some(settle(change()))
    }

    pub(in crate::subsystems::linux) fn volume_set_mode(
        &self,
        path: &[u8],
        mode: u32,
    ) -> Result<Option<i64>, Pending> {
        let set = (self.volume_at(path)?).map(|volume| settle(volume.set_mode(path, mode)));
        // The shared storage keeps the mode it computes.
        if set == Some(0) && shared::resolve(path).is_none() {
            self.volume_attributes_changed(path);
        }
        Ok(set)
    }

    pub(in crate::subsystems::linux) fn volume_remove(
        &self,
        path: &[u8],
        directory: bool,
    ) -> Result<Option<i64>, Pending> {
        let watched = (self.watched()).then(|| self.volume_key(path)).flatten();
        let removed = (self.volume_at(path)?).map(|volume| settle(volume.remove(path, directory)));
        if removed == Some(0)
            && let Some((key, kind)) = watched
        {
            self.volume_unlinked(key, kind);
            self.volume_notify_parent(path, inotify::DELETE | kind, 0);
        }
        Ok(removed)
    }

    /// A new link. Android refuses it in the shared storage. The private
    /// volume answers as a filesystem without links, because following one
    /// would need every path here to be resolved again.
    pub(in crate::subsystems::linux) fn volume_link(
        &self,
        path: &[u8],
    ) -> Result<Option<i64>, Pending> {
        Ok(self.volume_at(path)?.map(|volume| {
            if volume.shared.is_some() {
                EACCES
            } else if volume.status(path).is_ok() {
                EEXIST
            } else {
                EPERM
            }
        }))
    }

    pub(in crate::subsystems::linux) fn volume_rename(
        &mut self,
        old: &[u8],
        new: &[u8],
        replace: bool,
    ) -> Result<Option<i64>, Pending> {
        let watched = self.watched();
        let kind = (watched.then(|| self.volume_key(old)).flatten()).map_or(0, |(_, kind)| kind);
        let replaced = watched.then(|| self.volume_key(new)).flatten();
        let moved = match (self.volume_at(old)?, self.volume_at(new)?) {
            (None, None) => return Ok(None),
            (Some(from), Some(to)) if from.shared.is_some() != to.shared.is_some() => {
                return Ok(Some(-18)); // EXDEV
            }
            (Some(volume), Some(_)) => match volume.rename(old, new, replace) {
                Ok(moved) => moved,
                Err(errno) => return Ok(Some(errno)),
            },
            // What another grant owns never leaves it.
            _ => return Ok(Some(-18)), // EXDEV
        };
        let old = shared::resolve(old).map_or(Cow::Borrowed(old), Cow::Owned);
        let new = shared::resolve(new).map_or(Cow::Borrowed(new), Cow::Owned);
        for descriptor in self.opened.values_mut() {
            if descriptor.name == *old
                && matches!(&descriptor.content, Content::File(f)
                    if f.in_volume() && f.observed_inode == Some(moved))
            {
                descriptor.name = new.to_vec();
            }
        }
        if watched {
            self.move_cookie = self.move_cookie.wrapping_add(1).max(1);
            self.volume_notify_parent(&old, inotify::MOVED_FROM | kind, self.move_cookie);
            self.volume_notify_parent(&new, inotify::MOVED_TO | kind, self.move_cookie);
            let replaced = replaced.filter(|(key, _)| *key != moved);
            if let Some((key, 0)) = replaced {
                self.notify_observers(key, inotify::ATTRIB, &[], 0);
            }
            self.notify_observers(moved, inotify::MOVE_SELF, &[], 0);
            if let Some((key, _)) = replaced {
                self.volume_forget(key);
            }
        }
        Ok(Some(0))
    }

    /// fchmod of an open file of the volume.
    pub(in crate::subsystems::linux) fn volume_set_open_mode(
        &self,
        fd: i32,
        mode: u32,
    ) -> Option<i64> {
        let resource = match self.volume_file(fd, false)? {
            Ok(resource) => resource,
            Err(errno) => return Some(errno),
        };
        if resource.in_shared_storage() {
            return Some(0);
        }
        let change = || {
            let mut identity = Identity::of(&resource.file).map_err(host)?;
            let class = if resource.private_regular() {
                FILE
            } else {
                DIRECTORY
            };
            self.volume
                .as_ref()
                .ok_or(EIO)?
                .may_set_attributes(&identity, class)?;
            identity.mode = mode & 0o7777;
            identity.record(&resource.file).map_err(host)?;
            self.notify_file(&self.opened[&fd], inotify::ATTRIB);
            Ok(0)
        };
        Some(settle(change()))
    }
}
