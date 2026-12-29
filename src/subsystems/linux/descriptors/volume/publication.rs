//! Stage and publish named objects, keeping package scopes and labels together.

use super::*;

impl Volume {
    /// An inode only appears under its name once it has an identity.
    pub(super) fn publish(
        &self,
        parent: &Directory,
        name: &[u8],
        identity: &Identity,
        make: impl FnOnce(&[u8]) -> io::Result<File>,
        remove: impl FnOnce(&[u8]) -> io::Result<()>,
    ) -> Outcome<File> {
        let staging = deleted_name().map_err(host)?;
        let staging = staging.as_bytes();
        let publish = || {
            let file = make(staging)?;
            if self.shared.is_none() {
                identity.record(&file)?;
            }
            private_files::rename(&parent.file, staging, &parent.file, name, false)?;
            Ok(file)
        };
        publish().map_err(|error: io::Error| {
            let _ = remove(staging);
            -errno::of(&error)
        })
    }

    fn make_directory(&self, path: &[u8], mode: u32) -> Outcome<i64> {
        let (parent, name) = self.parent(path)?;
        let name = &*name;
        match self.find(&parent, name) {
            Ok(_) => return Err(EEXIST),
            Err(ENOENT) => {}
            Err(errno) => return Err(errno),
        }
        self.beyond_passage(path)?;
        self.change(&parent, ADD_NAME)?;
        let identity = self.newborn(&parent, mode, true);
        self.may_create(&identity, DIRECTORY)?;
        self.publish(
            &parent,
            name,
            &identity,
            |name| {
                private_files::make_directory(&parent.file, name)?;
                private_files::open_directory(&parent.file, name)
            },
            |name| private_files::remove_directory(&parent.file, name),
        )?;
        Ok(0)
    }

    pub(super) fn create_file(
        &self,
        parent: &Directory,
        name: &[u8],
        flags: u32,
        mode: u32,
    ) -> Outcome<File> {
        self.change(parent, ADD_NAME)?;
        let identity = self.newborn(parent, mode, false);
        self.may_create(&identity, FILE)?;
        self.require(&identity.label, FILE, file_access(flags))?;
        let made = self.publish(
            parent,
            name,
            &identity,
            |name| private_files::open(&parent.file, name, true, true, true),
            |name| private_files::remove(&parent.file, name),
        )?;
        if flags & O_APPEND != 0 || flags & 3 != 2 {
            return open_host(parent, name, flags);
        }
        Ok(made)
    }
}

// One name inside an APK directory, as libselinux's fts walk sees it:
// base.apk and the native library tree NativeLibraryHelper creates, lib/<abi>
// and the libraries extracted into it. Labels and policy still decide access.
pub(super) fn apk_tree_child(directory: &[u8], name: &[u8]) -> bool {
    let plain = !name.is_empty()
        && name.len() <= 255
        && !matches!(name, b"." | b"..")
        && !name.contains(&b'/')
        && !name.contains(&0);
    let parent = directory.rsplit(|b| *b == b'/').next().unwrap_or_default();
    let grandparent = directory
        .rsplitn(3, |b| *b == b'/')
        .nth(1)
        .unwrap_or_default();
    plain
        && match (grandparent, parent) {
            (_, b"lib") => ABIS.contains(&name),
            (b"lib", abi) if ABIS.contains(&abi) => name.ends_with(b".so"),
            _ => name == b"base.apk" || name == b"lib",
        }
}

// The class of a published package entry restoreconRecursive may relabel:
// the package directory, base.apk and the native library tree.
pub(super) fn published_apk_entry(path: &[u8]) -> Option<u16> {
    if package_directory(path) {
        return Some(DIRECTORY);
    }
    let (directory, name) = split_last(path)?;
    if package_directory(directory) {
        return match name {
            b"base.apk" => Some(FILE),
            b"lib" => Some(DIRECTORY),
            _ => None,
        };
    }
    let lib_of_package = |p: &[u8]| p.strip_suffix(b"/lib").is_some_and(package_directory);
    if lib_of_package(directory) {
        return apk_tree_child(directory, name).then_some(DIRECTORY);
    }
    let (lib, _) = split_last(directory)?;
    (lib_of_package(lib) && apk_tree_child(directory, name)).then_some(FILE)
}

impl Descriptors {
    pub(in crate::subsystems::linux) fn volume_make_directory(
        &self,
        path: &[u8],
        mode: u32,
    ) -> Result<Option<i64>, Pending> {
        // ActivityThread.setupGraphicsSupport also tries the default cache
        // before unlock. This Direct Boot worker only holds DE capabilities.
        if self.guest_uid() == 10010 && path == b"/data/user/0/dev.aether.home/cache" {
            return Ok(Some(EACCES));
        }
        if matches!(self.guest_uid(), 10009 | 10010)
            && self.by_path(path).is_some_and(|resource| {
                resource.owner == Some((self.guest_uid(), self.guest_uid() + 10000))
                    && resource.system_mode == Some(0o42771)
            })
        {
            return Ok(Some(-17)); // EEXIST on the pinned cache directory.
        }
        // artd is a read-only consumer of published APKs. Reject its
        // sibling oat directory without probing existence or granting
        // traversal. The caller handles the normal mkdirat error.
        if self.volume.as_ref().is_some_and(|v| v.apk_reader)
            && path.strip_suffix(b"/oat").is_some_and(package_directory)
        {
            return Ok(Some(EACCES));
        }
        // Whoever creates a whole path one component at a time, as VLC's media
        // library does, goes on only if what already exists says EEXIST.
        let named = path.strip_suffix(b"/").unwrap_or(path);
        if named == b"/storage" || self.shared.is_some() && shared::above_user(named) {
            return Ok(Some(EEXIST));
        }
        // Linux answers a mkdirat below an absent mount point with ENOENT.
        // ContextImpl.ensureExternalDirsExistOrFilter then reports the app's
        // external directory as unavailable, as on a device without that
        // volume. No host path is consulted.
        let mounted = self.shared.is_some() && shared::resolve(path).is_some();
        if external_storage(path) && !mounted && !self.has_path(path) {
            return Ok(Some(-errno::ENOENT));
        }
        // File.mkdirs climbs to the root after that failure; the root
        // always exists.
        if path == b"/" {
            return Ok(Some(-17)); // EEXIST
        }
        let made = (self.volume_at(path)?).map(|volume| settle(volume.make_directory(path, mode)));
        if made == Some(0) && self.watched() {
            self.volume_notify_parent(path, inotify::CREATE | inotify::ISDIR, 0);
        }
        Ok(made)
    }

    // libselinux walks the renamed package using fts and fstatat. Use the
    // pinned directory even if its original name has since been replaced.
    pub(in crate::subsystems::linux) fn apk_child_status(
        &self,
        fd: i32,
        name: &[u8],
    ) -> Result<Outcome<Status>, Pending> {
        let Some(descriptor) = self.opened.get(&fd) else {
            return Ok(Err(EBADF));
        };
        if !descriptor.name.starts_with(b"/data/app/") || !apk_tree_child(&descriptor.name, name) {
            return Err(Pending("relative stat outside APK directory"));
        }
        Ok((|| {
            let volume = self.volume.as_ref().ok_or(EACCES)?;
            let file = self.volume_file(fd, false).ok_or(EBADF)??;
            let directory = volume.enter(DirectoryFile::Borrowed(&file.file))?;
            if directory.identity.uid != UID
                || !matches!(directory.identity.label.as_str(), APK_DATA | APK_TEMP)
            {
                return Err(EACCES);
            }
            let found = volume.find(&directory, name)?;
            let metadata = &found.entry.metadata;
            if !(metadata.is_file() && metadata.nlink() == 1
                || metadata.is_dir() && name == b"lib"
                || metadata.is_dir() && descriptor.name.ends_with(b"/lib"))
                || found.identity.uid != UID
                || !matches!(found.identity.label.as_str(), APK_DATA | APK_TEMP)
            {
                return Err(EACCES);
            }
            volume.require(&found.identity.label, found.class(), GETATTR)?;
            Ok(status(found.entry.metadata, &found.identity))
        })())
    }

    // prepareStageDir and restoreconRecursive perform opposite transitions.
    pub(in crate::subsystems::linux) fn label_apk_stage(
        &self,
        path: &[u8],
        label: &[u8],
    ) -> Result<i64, Pending> {
        let stage = path
            .strip_prefix(b"/data/app/vmdl")
            .and_then(|s| s.strip_suffix(b".tmp"))
            .is_some_and(|s| !s.is_empty() && s.iter().all(u8::is_ascii_digit));
        let (source, target, class) = if stage {
            (APK_DATA, APK_TEMP, DIRECTORY)
        } else if let Some(class) = published_apk_entry(path) {
            (APK_TEMP, APK_DATA, class)
        } else {
            return Ok(EACCES);
        };
        if label.strip_suffix(&[0]) != Some(target.as_bytes()) {
            return Ok(EACCES);
        }
        let Some(volume) = self.volume_at(path)? else {
            return Ok(EACCES);
        };
        Ok(settle((|| {
            let (parent, name) = volume.parent(path)?;
            let found = volume.find(&parent, &name)?;
            let observed = &found.entry.metadata;
            if found.class() != class
                || parent.identity.uid != UID
                || parent.identity.label != APK_DATA
            {
                return Err(EACCES);
            }
            let file = if class == DIRECTORY {
                private_files::open_directory(&parent.file, &name).map_err(host)?
            } else {
                if !observed.is_file() || observed.nlink() != 1 {
                    return Err(EACCES);
                }
                private_files::open(&parent.file, &name, true, false, false).map_err(host)?
            };
            if inode(&file)? != (observed.dev(), observed.ino()) {
                return Err(EACCES);
            }
            let mut identity = Identity::of(&file).map_err(host)?;
            if identity.uid != UID || identity.gid != UID || identity.label != source {
                return Err(EACCES);
            }
            volume.require(source, class, RELABEL_FROM)?;
            volume.require(target, class, RELABEL_TO)?;
            identity.label = target.into();
            identity.record(&file).map_err(host)?;
            Ok(0)
        })()))
    }

    pub(in crate::subsystems::linux) fn apk_label(
        &self,
        path: &[u8],
    ) -> Result<Outcome<Vec<u8>>, Pending> {
        if !path.starts_with(b"/data/app/") {
            return Err(Pending("lgetxattr beyond APK directory"));
        }
        let volume = self
            .volume_at(path)?
            .ok_or(Pending("no private APK volume"))?;
        Ok((|| {
            let (parent, name) = volume.parent(path)?;
            let found = volume.find(&parent, &name)?;
            volume.require(&found.identity.label, found.class(), GETATTR)?;
            let mut bytes = found.identity.label.into_bytes();
            bytes.push(0);
            Ok(bytes)
        })())
    }

    pub(in super::super) fn apk_snapshot(
        &self,
        fd: i32,
    ) -> Outcome<super::super::super::memory::FileMapping> {
        let resource = self.volume_file(fd, false).ok_or(EBADF)??;
        let descriptor = &self.opened[&fd];
        if descriptor.status_flags & 3 != 0
            || !resource.private_regular()
            || resource.sealed.is_some()
            || !descriptor.name.starts_with(b"/data/app/")
            || !descriptor.name.ends_with(b".apk")
        {
            return Err(EACCES);
        }
        let identity = Identity::of(&resource.file).map_err(host)?;
        let published = descriptor
            .name
            .strip_suffix(b"/base.apk")
            .is_some_and(package_directory);
        if identity.uid != UID
            || identity.gid != UID
            || !(identity.label == APK_TEMP || published && identity.label == APK_DATA)
        {
            return Err(EACCES);
        }
        let volume = self.volume.as_ref().ok_or(EACCES)?;
        volume.require(&identity.label, FILE, READ | MAP)?;
        let file = private_files::readonly_clone(
            &volume.root,
            &resource.file,
            &deleted_name().map_err(host)?,
        )
        .map_err(host)?;
        Ok(super::super::super::memory::FileMapping {
            file: Arc::new(file),
            name: Arc::from(descriptor.name.as_slice()),
            relro: None,
            late: None,
        })
    }

    pub(in super::super) fn writable_stage(&self, fd: i32) -> Outcome<&FileResource> {
        let resource = self.volume_file(fd, true).ok_or(EBADF)??;
        if !resource.private_regular() || resource.sealed.is_some() {
            return Err(EACCES);
        }
        let identity = Identity::of(&resource.file).map_err(host)?;
        if identity.uid != UID || identity.label != "u:object_r:apk_tmp_file:s0" {
            return Err(EACCES);
        }
        self.volume
            .as_ref()
            .ok_or(EACCES)?
            .require(&identity.label, FILE, WRITE)?;
        Ok(resource)
    }

    /// The label of a file with its final NUL, and nothing in place of the one
    /// that every shared file has.
    pub(in crate::subsystems::linux) fn volume_label(
        &self,
        path: &[u8],
    ) -> Result<Option<Outcome<Option<Vec<u8>>>>, Pending> {
        let Some(volume) = self.volume_at(path)? else {
            return Ok(None);
        };
        let label = || {
            let (parent, name) = volume.parent(path)?;
            Ok(volume.shown_label(&volume.find(&parent, &name)?.identity))
        };
        Ok(Some(label()))
    }

    pub(in crate::subsystems::linux) fn volume_open_label(
        &self,
        fd: i32,
    ) -> Option<Outcome<Option<Vec<u8>>>> {
        let resource = match self.volume_file(fd, false)? {
            Ok(resource) => resource,
            Err(errno) => return Some(Err(errno)),
        };
        let volume = self.volume_of(resource)?;
        let identity = volume.identity(&resource.file);
        Some(identity.map(|identity| volume.shown_label(&identity)))
    }

    /// fchown by an app. It has no capability to give a file away, so only
    /// the owner and group that the file already has are accepted.
    pub(in super::super) fn volume_set_open_owner(
        &self,
        fd: i32,
        uid: u32,
        gid: u32,
    ) -> Option<i64> {
        const KEEP: u32 = u32::MAX;
        let resource = self.volume_file(fd, false)?.ok()?;
        let volume = self.volume_of(resource)?;
        volume.scope.as_ref()?;
        let change = || {
            let now = volume.identity(&resource.file)?;
            if ![KEEP, now.uid].contains(&uid) || ![KEEP, now.gid].contains(&gid) {
                return Err(EPERM);
            }
            Ok(0)
        };
        Some(settle(change()))
    }

    /// PackageInstaller requests mode zero, offset zero on a new staging file.
    pub(in crate::subsystems::linux) fn allocate_stage(
        &self,
        fd: i32,
        mode: u32,
        offset: i64,
        length: i64,
    ) -> i64 {
        if let Some(outcome) = self.volume_allocate(fd, mode, offset, length) {
            return outcome;
        }
        if offset < 0 || length <= 0 {
            return EINVAL;
        }
        if mode != 0 || offset != 0 {
            return -95;
        }
        if length as u64 > MAX_FILE_SIZE {
            return EFBIG;
        }
        let allocate = || {
            let resource = self.writable_stage(fd)?;
            private_files::allocate_empty(&resource.file, length).map_err(host)?;
            self.notify_file(&self.opened[&fd], inotify::MODIFY);
            Ok(0)
        };
        settle(allocate())
    }
}
