//! Install projections and open a child only inside the granted directory.

use super::*;

impl Descriptors {
    pub(in crate::subsystems::linux) fn grant_eventhub_power(&mut self) -> io::Result<()> {
        const CAPABILITY_2_CLASS: u16 = 46;
        const BLOCK_SUSPEND: u32 = 1 << 4;
        let domain = self.server_directory_domain()?;
        if !self.has_path(DEVICE_ROOT) || !domain.has_suspend_authority() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        domain.require_initial_access(
            domain.security_context(),
            CAPABILITY_2_CLASS,
            BLOCK_SUSPEND,
        )?;
        self.eventhub_power = true;
        Ok(())
    }

    /// Give EventHub the guest device root. The underlying directory and any
    /// entries on the host stay outside the guest's file namespace.
    pub(in crate::subsystems::linux) fn grant_device_root(
        &mut self,
        directory: File,
    ) -> io::Result<()> {
        if self.has_path(DEVICE_ROOT) {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        self.server_directory_domain()?.require_initial_access(
            DEVICE.label,
            DIRECTORY_CLASS,
            READ_OPEN_GETATTR | SEARCH | WATCH,
        )?;
        self.place_directory(
            DEVICE_ROOT,
            directory,
            Vec::new(),
            Some(BTreeSet::new()),
            SERVER_UMASK,
            &DEVICE,
        )
    }

    pub(in crate::subsystems::linux) fn publish_system_directory(
        &mut self,
        path: &[u8],
        directory: File,
        children: Vec<(Vec<u8>, File)>,
    ) -> io::Result<()> {
        if !path.starts_with(b"/data/system/") || self.has_path(path) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        self.publish_directory(path, directory, children, None)
    }

    /// Hand system_server one of the empty state directories it expects.
    pub(in crate::subsystems::linux) fn grant_server_state(
        &mut self,
        path: &[u8],
        directory: File,
    ) -> io::Result<()> {
        let Some((_, placement)) = SERVER_STATE.iter().find(|(known, _)| *known == path) else {
            return Err(io::ErrorKind::InvalidInput.into());
        };
        if self.has_path(path) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        self.authorize_directory(placement)?;
        self.place_directory(path, directory, Vec::new(), None, SERVER_UMASK, placement)
    }

    /// Let system_server rewrite its own files in the otherwise read-only
    /// `/data/system`: the display configuration and, when the session keeps
    /// them, the PackageManager settings.
    pub(in crate::subsystems::linux) fn grant_system_state(
        &mut self,
        packages: bool,
    ) -> io::Result<()> {
        let root = SYSTEM;
        let directory = self.exports.get(root).ok_or(io::ErrorKind::NotFound)?;
        if !self.binder_domain().is_some_and(|d| d.is_system_server())
            || directory.owner != Some((SYSTEM_UID, SYSTEM_UID))
            || directory.private_mode.is_some()
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let handle = directory.file.try_clone()?;
        let mut names = [
            b"display-manager-state.xml".to_vec(),
            b"display-manager-state.xml.new".to_vec(),
            b"display-manager-state.xml.bak".to_vec(),
        ]
        .into_iter()
        .collect::<BTreeSet<_>>();
        let mut existing = Vec::new();
        for name in &names {
            match crate::platforms::private_files::open(&handle, name, true, false, false) {
                Ok(file) => existing.push((name.clone(), file)),
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
        }
        if !packages {
            return self.publish_directory(root, handle, existing, Some(names));
        }
        let (added, mut restored) = self.grant_package_files(&handle)?;
        names.extend(added);
        existing.append(&mut restored.children);
        self.publish_directory(root, handle, existing, Some(names))?;
        self.seal_restored(restored);
        Ok(())
    }

    pub(in super::super) fn publish_directory(
        &mut self,
        path: &[u8],
        directory: File,
        children: Vec<(Vec<u8>, File)>,
        allowed: Option<BTreeSet<Vec<u8>>>,
    ) -> io::Result<()> {
        self.authorize_directory(&SYSTEM_DATA)?;
        let umask = if allowed.is_some() { SERVER_UMASK } else { 0 };
        self.place_directory(path, directory, children, allowed, umask, &SYSTEM_DATA)
    }

    /// The pinned policy must let the admitted system_server use the label.
    fn authorize_directory(&self, placement: &Placement) -> io::Result<()> {
        let domain = self.server_directory_domain()?;
        for (class, required) in [
            (
                DIRECTORY_CLASS,
                READ_OPEN_GETATTR | SEARCH | WATCH | WRITE | CHANGE_NAMES,
            ),
            (FILE_CLASS, READ_OPEN_GETATTR | WRITE | WATCH | CHANGE_FILE),
        ] {
            domain.require_initial_access(placement.label, class, required)?;
        }
        Ok(())
    }

    fn server_directory_domain(
        &self,
    ) -> io::Result<Arc<crate::subsystems::android::binder::Domain>> {
        let denied = || io::Error::from(io::ErrorKind::PermissionDenied);
        let domain = self.binder_domain().ok_or_else(denied)?;
        if !crate::platforms::process::is_initial_thread()
            || !domain.is_system_server()
            || domain.uid() != SYSTEM_UID
        {
            return Err(denied());
        }
        Ok(domain)
    }

    pub(super) fn place_directory(
        &mut self,
        path: &[u8],
        directory: File,
        children: Vec<(Vec<u8>, File)>,
        allowed: Option<BTreeSet<Vec<u8>>>,
        umask: u32,
        placement: &Placement,
    ) -> io::Result<()> {
        let denied = || io::Error::from(io::ErrorKind::PermissionDenied);
        if !super::super::exports::absolute(path)
            || self.private_directories.contains_key(path)
            || children.len() > 1024
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let stat = directory.metadata()?;
        if !stat.is_dir() || stat.mode() & 0o7777 != 0o700 {
            return Err(denied());
        }
        let mut names = BTreeSet::new();
        let mut entries = Vec::new();
        for (name, file) in children {
            if name.is_empty()
                || name.len() > 255
                || name.contains(&0)
                || name.contains(&b'/')
                || matches!(name.as_slice(), b"." | b"..")
                || !names.insert(name.clone())
            {
                return Err(io::ErrorKind::InvalidInput.into());
            }
            let child_path = [path, b"/", &name].concat();
            let meta = file.metadata()?;
            let linked =
                crate::platforms::private_files::open(&directory, &name, true, false, false)?
                    .metadata()?;
            if self.has_path(&child_path)
                || !crate::platforms::unix_rights::read_only_regular(&file)?
                || (linked.dev(), linked.ino()) != (meta.dev(), meta.ino())
                || meta.uid() != stat.uid()
                || meta.nlink() != 1
                || meta.mode() & 0o7777 != 0o600
            {
                return Err(denied());
            }
            entries.push((child_path, file, 0o100600, (meta.dev(), meta.ino())));
        }
        if !self.has_path(path) {
            entries.push((
                path.to_vec(),
                directory,
                placement.mode,
                (stat.dev(), stat.ino()),
            ));
        }

        let make_entry = |file: File, mode, key| FileResource {
            file: Arc::new(file),
            owner: Some(if mode == placement.mode {
                placement.owner
            } else {
                (SYSTEM_UID, SYSTEM_UID)
            }),
            system_mode: None,
            private_mode: Some(mode),
            sealed: None,
            transferable: false,
            volume: None,
            observed_inode: Some(key),
        };
        for (name, file, mode, key) in entries {
            self.exports.insert(name, make_entry(file, mode, key));
        }
        self.private_directories.insert(
            path.to_vec(),
            PrivateDirectory {
                entries: names,
                umask,
                allowed,
            },
        );
        Ok(())
    }
}

impl Descriptors {
    pub(in crate::subsystems::linux) fn private_open(
        &mut self,
        path: &[u8],
        flags: u32,
        mode: u32,
    ) -> Option<Result<i64, crate::linux::Pending>> {
        // Both slices borrow this path. The table stays exclusively held
        // from the allowlist decision through descriptor publication.
        let child = self.private_child(path)?;
        Some(self.open_private_file(path, child, flags, mode))
    }

    fn open_private_file(
        &mut self,
        path: &[u8],
        (parent, name): (&[u8], &[u8]),
        flags: u32,
        mode: u32,
    ) -> Result<i64, crate::linux::Pending> {
        use super::super::{
            Content, Descriptor, O_CLOEXEC, O_DIRECTORY, O_LARGEFILE, O_NOFOLLOW, O_PATH,
        };
        use crate::subsystems::linux::inotify;
        const CREAT: u32 = 0x40;
        const EXCL: u32 = 0x80;
        const TRUNC: u32 = 0x200;
        if !super::super::exports::absolute(path) {
            return Ok(-13);
        }
        if name.len() > 255 {
            return Ok(-36);
        }
        if flags & O_PATH != 0 {
            return self.open(path, flags);
        }
        if flags & !(3 | O_CLOEXEC | O_LARGEFILE | O_NOFOLLOW | O_DIRECTORY | CREAT | EXCL | TRUNC)
            != 0
        {
            return Err(crate::linux::Pending(
                "openat: flags fora do diretório privado",
            ));
        }
        if flags & 3 == 3 || (flags & TRUNC != 0 && flags & 3 == 0) {
            return Ok(-22);
        }
        // Reuse only the guest projection. The newly opened host handle
        // must still match its inode, mode and link count before truncation.
        let existing = self.exports.get(path);
        let created = existing.is_none();
        if created && flags & CREAT == 0 {
            return Ok(-2);
        }
        if !created && flags & (CREAT | EXCL) == CREAT | EXCL {
            return Ok(-17);
        }
        if let Some(sealed) = existing.filter(|f| f.sealed.is_some()) {
            if flags & (3 | TRUNC) != 0 {
                return Ok(-1);
            }
            if super::super::protected::verified_view(sealed, self.integrity.as_ref()).is_err() {
                return Ok(-5);
            }
        }
        if flags & O_DIRECTORY != 0 {
            return Ok(if created { -2 } else { -20 });
        }
        if created {
            // libcore requests 0666. The system_server umask keeps the
            // physical backing private at 0600.
            let projection = &self.private_directories[parent];
            if mode & !projection.umask & 0o7777 != 0o600 {
                return Err(crate::linux::Pending("criação requer modo privado 0600"));
            }
            if crate::subsystems::linux::creation_label::current().as_deref()
                != super::super::package_state::creation_label(path)
            {
                return Err(crate::linux::Pending("rótulo de criação fora da concessão"));
            }
            if projection.entries.len() >= 1024 {
                return Ok(-28);
            }
        }
        let Some(fd) = self.next_fd() else {
            return Ok(-24);
        };
        let directory = &self.exports[parent].file;
        let file = match crate::platforms::private_files::open(
            directory,
            name,
            flags & 3 != 1,
            flags & 3 != 0,
            created,
        ) {
            Ok(file) => file,
            Err(e) => return Ok(errno(e)),
        };
        let metadata = file
            .metadata()
            .map_err(|_| crate::linux::Pending("fstat privado"))?;
        let key = (metadata.dev(), metadata.ino());
        if !metadata.is_file()
            || metadata.nlink() != 1
            || metadata.mode() & 0o7777 != 0o600
            || existing.is_some_and(|f| f.observed_inode != Some(key))
        {
            return Ok(-13);
        }
        if flags & TRUNC != 0
            && let Err(e) = file.set_len(0)
        {
            return Ok(errno(e));
        }
        let open = FileResource {
            file: Arc::new(file),
            owner: existing
                .and_then(|f| f.owner)
                .or(Some((SYSTEM_UID, SYSTEM_UID))),
            observed_inode: Some(key),
            system_mode: None,
            private_mode: existing.and_then(|f| f.private_mode).or(Some(0o100600)),
            sealed: existing.and_then(|f| f.sealed),
            transferable: false,
            volume: None,
        };
        if created {
            self.exports.insert(path.to_vec(), open.clone());
            self.private_directories
                .get_mut(parent)
                .unwrap()
                .entries
                .insert(name.to_vec());
            self.notify_parent(path, inotify::CREATE, 0);
        }
        self.opened.insert(
            fd,
            Descriptor {
                content: Content::File(open),
                name: path.to_vec(),
                offset: 0,
                cloexec: flags & O_CLOEXEC != 0,
                status_flags: O_LARGEFILE | (flags & (3 | O_NOFOLLOW)),
            },
        );
        self.notify_file(&self.opened[&fd], inotify::OPEN);
        if !created && flags & TRUNC != 0 {
            self.notify_parent(path, inotify::MODIFY, 0);
        }
        Ok(i64::from(fd))
    }
}
