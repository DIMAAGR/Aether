//! Resolve admitted names and open descriptions. Grants stay per operation.

use super::*;

impl Volume {
    /// The directory that holds the last component of a path, and that name.
    pub(super) fn parent<'a>(&self, path: &'a [u8]) -> Outcome<(Directory<'_>, Cow<'a, [u8]>)> {
        if let Some(access) = &self.shared {
            let path = shared::resolve(path).ok_or(ENOENT)?;
            if access.reach(&path) == shared::Reach::Nothing {
                return Err(EACCES);
            }
            let (directory, name) = self.parent_below(&path)?;
            return Ok((directory, name.to_vec().into()));
        }
        let (directory, name) = self.parent_below(path)?;
        Ok((directory, name.into()))
    }

    /// Refuse a change of a shared directory that the app only goes through.
    pub(super) fn beyond_passage(&self, path: &[u8]) -> Outcome<()> {
        match &self.shared {
            Some(access)
                if shared::resolve(path).map(|path| access.reach(&path))
                    != Some(shared::Reach::Everything) =>
            {
                Err(EACCES)
            }
            _ => Ok(()),
        }
    }

    fn parent_below<'a>(&self, path: &'a [u8]) -> Outcome<(Directory<'_>, &'a [u8])> {
        let (root, mut rest) = match &self.scope {
            Some(scope) => scope
                .iter()
                .find_map(|(prefix, target)| {
                    scoped(path, prefix).map(|rest| (target.directory(&self.root), rest))
                })
                .ok_or(ENOENT)?,
            None => (&self.root, path.strip_prefix(ROOT).ok_or(ENOENT)?),
        };
        while let Some(shorter) = rest.strip_suffix(b"/") {
            rest = shorter;
        }
        let mut directory = self.enter(DirectoryFile::Borrowed(root))?;
        let (bind, target) = USER_BIND;
        if self.scope.is_some() {
            // The private directory is the root. Nothing above it is named.
        } else if let Some(inner) = rest.strip_prefix(bind) {
            match inner {
                b"" => rest = target,
                [b'/', inner @ ..] => {
                    directory = self.descend(&directory, target)?;
                    rest = inner;
                }
                _ => {}
            }
        }
        let (parents, name) = match rest.iter().rposition(|byte| *byte == b'/') {
            Some(at) => (&rest[..at], &rest[at + 1..]),
            None => (&b""[..], rest),
        };
        for part in parents.split(|byte| *byte == b'/') {
            match part {
                b"" | b"." => {}
                part => directory = self.descend(&directory, part)?,
            }
        }
        if name.len() > 255 {
            return Err(-36);
        }
        Ok((directory, name))
    }

    fn descend(&self, parent: &Directory, name: &[u8]) -> Outcome<Directory<'_>> {
        let next = private_files::open_directory(&parent.file, name).map_err(host)?;
        self.enter(DirectoryFile::Owned(next))
    }

    pub(super) fn find(&self, parent: &Directory, name: &[u8]) -> Outcome<Found> {
        let entry = private_files::entry(&parent.file, name).map_err(host)?;
        if entry.metadata.is_symlink() {
            return Err(ELOOP);
        }
        let identity = if self.shared.is_some() {
            shared::identity(entry.metadata.is_dir())
        } else {
            Identity::of_entry(&entry).map_err(host)?
        };
        if self.apk_reader
            && (!entry.metadata.is_file()
                || entry.metadata.nlink() != 1
                || identity.uid != UID
                || identity.gid != UID
                || identity.label != APK_DATA)
        {
            return Err(EACCES);
        }
        Ok(Found { entry, identity })
    }

    /// The host file of an open the caller may make. `found` is what the name
    /// was a moment ago: the open follows no link and says what it opened.
    fn open_found(
        &self,
        parent: &Directory,
        name: &[u8],
        flags: u32,
        found: &Found,
    ) -> Outcome<File> {
        if found.is_directory() {
            if flags & 3 != 0 || flags & (O_CREAT | O_TRUNC) != 0 {
                return Err(EISDIR);
            }
            if flags & O_PATH == 0 {
                self.permit(&found.identity, 4)?;
                self.require(&found.identity.label, DIRECTORY, READ | OPEN)?;
            }
            return private_files::open_directory(&parent.file, name).map_err(host);
        }
        if flags & O_DIRECTORY != 0 {
            return Err(ENOTDIR);
        }
        if flags & O_PATH != 0 {
            return private_files::open(&parent.file, name, true, false, false).map_err(host);
        }
        self.permit(
            &found.identity,
            [4, 2, 6][(flags & 3) as usize] | if flags & O_TRUNC != 0 { 2 } else { 0 },
        )?;
        let truncation = if flags & O_TRUNC != 0 {
            WRITE | SETATTR
        } else {
            0
        };
        self.require(
            &found.identity.label,
            FILE,
            OPEN | truncation | file_access(flags),
        )?;
        let file = open_host(parent, name, flags)?;
        if flags & O_TRUNC != 0 {
            let _guard = self.resize_guard(&file)?;
            self.recovery.borrow().allow_resize(&file, 0)?;
            file.set_len(0).map_err(host)?;
        }
        Ok(file)
    }

    pub(super) fn open(&self, path: &[u8], flags: u32, mode: u32) -> Outcome<File> {
        let (parent, name) = self.parent(path)?;
        let name = &*name;
        if flags & O_PATH == 0 {
            self.beyond_passage(path)?;
        }
        match self.find(&parent, name) {
            Err(ENOENT) if flags & O_CREAT != 0 && path.ends_with(b"/") => Err(EISDIR),
            Err(ENOENT) if flags & O_CREAT != 0 => self.create_file(&parent, name, flags, mode),
            Ok(_) if flags & (O_CREAT | O_EXCL) == O_CREAT | O_EXCL => Err(EEXIST),
            Ok(found) => self.open_found(&parent, name, flags, &found),
            Err(errno) => Err(errno),
        }
    }

    pub(super) fn status(&self, path: &[u8]) -> Outcome<Status> {
        let (parent, name) = self.parent(path)?;
        let found = self.find(&parent, &name)?;
        self.require(&found.identity.label, found.class(), GETATTR)?;
        Ok(status(found.entry.metadata, &found.identity))
    }

    /// The inode that a watch follows, for a caller who may read it.
    fn observed(&self, path: &[u8]) -> Outcome<Metadata> {
        self.beyond_passage(path)?;
        let (parent, name) = self.parent(path)?;
        let found = self.find(&parent, &name)?;
        self.permit(&found.identity, 4)?;
        self.require(&found.identity.label, found.class(), READ)?;
        self.require(&found.identity.label, found.class(), GETATTR)?;
        Ok(found.entry.metadata)
    }

    fn access(&self, path: &[u8], wanted: u32) -> Outcome<i64> {
        let (parent, name) = self.parent(path)?;
        let found = self.find(&parent, &name)?;
        if wanted & 6 != 0 {
            self.beyond_passage(path)?;
        }
        self.permit(&found.identity, wanted)?;
        let mut access = 0;
        if wanted & 4 != 0 {
            access |= READ;
        }
        if wanted & 2 != 0 {
            access |= WRITE;
        }
        if wanted & 1 != 0 {
            access |= if found.is_directory() {
                SEARCH
            } else {
                1 << 14
            };
        }
        self.require(&found.identity.label, found.class(), access)?;
        Ok(0)
    }
}

// The external storage mount points of Android 15 init.rc. Without the grant
// of the shared storage nothing exists below them.
pub(super) fn external_storage(path: &[u8]) -> bool {
    [b"/sdcard".as_slice(), b"/storage", b"/mnt/user"]
        .iter()
        .any(|root| {
            path.strip_prefix(*root)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(b"/"))
        })
        && !path[1..]
            .split(|b| *b == b'/')
            .any(|part| matches!(part, b"" | b"." | b".."))
}

// Android 15 PackageManagerServiceUtils.getNextCodePath uses two independent
// 16-byte URL-safe base64 suffixes. Names restrict scope, never grant access.
pub(super) fn package_directory(path: &[u8]) -> bool {
    fn suffix(s: &[u8]) -> bool {
        s.len() == 24
            && s.ends_with(b"==")
            && s[..22]
                .iter()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    }
    let Some(rest) = path.strip_prefix(b"/data/app/~~") else {
        return false;
    };
    let mut parts = rest.split(|b| *b == b'/');
    let (Some(level), Some(package), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    suffix(level)
        && package.len() > 25
        && package[package.len() - 25] == b'-'
        && suffix(&package[package.len() - 24..])
}

// What follows a scope prefix, if the path lies strictly below it.
pub(super) fn scoped<'a>(path: &'a [u8], prefix: &[u8]) -> Option<&'a [u8]> {
    let rest = path.strip_prefix(prefix)?.strip_prefix(b"/")?;
    (!rest.iter().all(|b| *b == b'/')).then_some(rest)
}

fn is_root(path: &[u8]) -> bool {
    path == ROOT || path == ROOT.strip_suffix(b"/").unwrap_or(ROOT)
}

pub(super) fn inode(file: &File) -> Outcome<(u64, u64)> {
    let metadata = file.metadata().map_err(host)?;
    Ok((metadata.dev(), metadata.ino()))
}

pub(super) fn file_access(flags: u32) -> u32 {
    let write = if flags & O_APPEND != 0 { APPEND } else { WRITE };
    match flags & 3 {
        0 => READ,
        1 => write,
        _ => READ | write,
    }
}

pub(super) fn open_host(parent: &Directory, name: &[u8], flags: u32) -> Outcome<File> {
    let (read, write) = (flags & 3 != 1, flags & 3 != 0);
    if write && flags & O_APPEND != 0 {
        return private_files::open_for_append(&parent.file, name, read).map_err(host);
    }
    private_files::open(&parent.file, name, read, write, false).map_err(host)
}

impl Descriptors {
    // Called only on a non-O_PATH open of the canonical /data/system export.
    // Resolve under the admitted volume root at open time so that renaming
    // a directory or reusing a guest fd cannot redirect a later flush.
    pub(in super::super) fn bind_system_sync(&self, resource: &mut FileResource) -> Outcome<()> {
        use super::super::private_directory::SYSTEM;
        let Some(volume) = &self.volume else {
            return Ok(());
        };
        if !self.private_directories.contains_key(SYSTEM) {
            return Ok(());
        }
        let directory = volume.open(SYSTEM, O_DIRECTORY | O_NOFOLLOW, 0)?;
        let identity = Identity::of(&directory).map_err(host)?;
        if (identity.uid, identity.gid) != (UID, UID) || resource.owner != Some((UID, UID)) {
            return Err(EACCES);
        }
        resource.volume = Some(Backing::SystemDirectory(Arc::new(directory)));
        Ok(())
    }

    /// The volume, for a path that no other grant owns.
    pub(super) fn volume_at(&self, path: &[u8]) -> Result<Option<&Volume>, Pending> {
        if let Some(volume) = &self.shared
            && !path.contains(&0)
            && shared::resolve(path).is_some()
        {
            return Ok(Some(volume));
        }
        if !path.starts_with(ROOT) || path.contains(&0) {
            return Ok(None);
        }
        let Some(volume) = &self.volume else {
            return Ok(None);
        };
        if self.has_path(path) || self.private_child(path).is_some() {
            return Ok(None);
        }
        // An app volume answers only below its own private directories.
        if let Some(scope) = &volume.scope
            && !scope
                .iter()
                .any(|(prefix, _)| scoped(path, prefix).is_some())
        {
            return Ok(None);
        }
        if path.split(|byte| *byte == b'/').any(|part| part == b"..") {
            return Err(Pending("caminho com .. no volume de dados"));
        }
        if volume.apk_reader
            && !path
                .strip_suffix(b"/base.apk")
                .is_some_and(package_directory)
        {
            return Ok(None);
        }
        Ok(Some(volume))
    }

    pub(in crate::subsystems::linux) fn volume_open(
        &mut self,
        path: &[u8],
        flags: u32,
        mode: u32,
    ) -> Result<Option<i64>, Pending> {
        const KNOWN: u32 = 3
            | O_CREAT
            | O_EXCL
            | O_TRUNC
            | O_APPEND
            | O_NONBLOCK
            | O_SYNC
            | O_CLOEXEC
            | O_LARGEFILE
            | O_NOFOLLOW
            | O_DIRECTORY
            | O_PATH;
        let Some(volume) = self.volume_at(path)? else {
            return Ok(None);
        };
        if volume.apk_reader && flags & !(O_CLOEXEC | O_NOFOLLOW | O_LARGEFILE) != 0 {
            return Ok(Some(EACCES));
        }
        if flags & !KNOWN != 0 {
            return Err(Pending("openat: flags fora do volume de dados"));
        }
        let flags = if flags & O_PATH != 0 {
            flags & (O_PATH | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC)
        } else {
            flags
        };
        if flags & 3 == 3 || flags & (O_CREAT | O_DIRECTORY) == O_CREAT | O_DIRECTORY {
            return Ok(Some(EINVAL));
        }
        let Some(fd) = self.next_fd() else {
            return Ok(Some(-24));
        };
        let open = || -> Outcome<FileResource> {
            let file = volume.open(path, flags, mode)?;
            let metadata = file.metadata().map_err(host)?;
            let identity = volume.identity(&file)?;
            let status = status(metadata, &identity);
            Ok(FileResource {
                observed_inode: Some((status.metadata.dev(), status.metadata.ino())),
                owner: Some(status.owner),
                private_mode: Some(status.mode),
                file: Arc::new(file),
                system_mode: None,
                sealed: None,
                transferable: false,
                volume: Some(if volume.shared.is_some() {
                    Backing::Shared(Listing::default())
                } else {
                    Backing::Direct(Listing::default())
                }),
            })
        };
        let watched = self.watched();
        let existed = watched && self.volume_key(path).is_some();
        let resource = match open() {
            Ok(resource) => resource,
            Err(errno) => return Ok(Some(errno)),
        };
        // /proc/self/fd names the file by the path of the mount.
        let name = match volume.shared {
            Some(_) => shared::resolve(path).unwrap_or_default(),
            None => path.to_vec(),
        };
        self.opened.insert(
            fd,
            Descriptor {
                content: Content::File(resource),
                name,
                offset: 0,
                cloexec: flags & O_CLOEXEC != 0,
                status_flags: O_LARGEFILE
                    | flags & !(O_CREAT | O_EXCL | O_TRUNC | O_CLOEXEC | O_LARGEFILE),
            },
        );
        if watched {
            if !existed {
                self.volume_notify_parent(path, inotify::CREATE, 0);
            }
            self.notify_file(&self.opened[&fd], inotify::OPEN);
            if existed && flags & O_TRUNC != 0 {
                self.notify_file(&self.opened[&fd], inotify::MODIFY);
            }
        }
        Ok(Some(i64::from(fd)))
    }

    // PackageManagerServiceUtils checks each relative prefix before mkdir.
    // Resolve only metadata queries at the guest root, never at the host cwd.
    pub(in crate::subsystems::linux) fn data_lookup<'a>(&self, path: &'a [u8]) -> Cow<'a, [u8]> {
        if self.volume.is_some()
            && (path == b"data" || path.starts_with(b"data/"))
            && super::super::super::runtime::child_of_cwd(b"data").as_deref() == Some(b"/data")
        {
            return [b"/".as_slice(), path].concat().into();
        }
        path.into()
    }

    /// Whether a volume answers for the path, without looking the name up.
    pub(in crate::subsystems::linux) fn on_volume(&self, path: &[u8]) -> Result<bool, Pending> {
        Ok(self.volume_at(path)?.is_some())
    }

    pub(in crate::subsystems::linux) fn volume_status(
        &self,
        path: &[u8],
    ) -> Result<Option<Result<Status, i64>>, Pending> {
        Ok(self.volume_at(path)?.map(|volume| volume.status(path)))
    }

    pub(in crate::subsystems::linux) fn volume_access(
        &self,
        path: &[u8],
        wanted: u32,
    ) -> Result<Option<i64>, Pending> {
        Ok(self
            .volume_at(path)?
            .map(|volume| settle(volume.access(path, wanted))))
    }

    pub(in crate::subsystems::linux) fn volume_filesystem(
        &self,
        path: &[u8],
    ) -> Result<Option<Result<[u8; 120], i64>>, Pending> {
        // The mount point, which other grants may list, is on the volume too,
        // and so is a directory below it that the session published itself,
        // such as the cache of the app.
        if (is_root(path) || path.starts_with(ROOT) && self.has_path(path))
            && let Some(volume) = &self.volume
        {
            return Ok(Some(Ok(volume.filesystem())));
        }
        Ok(self
            .volume_at(path)?
            .map(|volume| volume.status(path).map(|_| volume.filesystem())))
    }

    pub(super) fn volume_of(&self, resource: &FileResource) -> Option<&Volume> {
        if resource.in_shared_storage() {
            self.shared.as_ref()
        } else {
            self.volume.as_ref()
        }
    }

    /// statfs of an open file of the volume.
    pub(in super::super) fn filesystem_of(&self, resource: &FileResource) -> Option<[u8; 120]> {
        let volume = self.volume_of(resource)?;
        resource.in_volume().then(|| volume.filesystem())
    }

    /// The file that a watch follows, when it is on a volume. Watching needs
    /// the right to read it.
    pub(in crate::subsystems::linux) fn volume_watch(
        &self,
        path: &[u8],
        only_directory: bool,
    ) -> Result<Option<Outcome<(u64, u64)>>, Pending> {
        let Some(volume) = self.volume_at(path)? else {
            return Ok(None);
        };
        let watched = || {
            let metadata = volume.observed(path)?;
            if only_directory && !metadata.is_dir() {
                return Err(-20); // ENOTDIR
            }
            Ok((metadata.dev(), metadata.ino()))
        };
        Ok(Some(watched()))
    }
}
