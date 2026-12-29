//! Mediated projection of private Android directories from session-owned handles.
//! Android access vectors come from the pinned enforcing policy of the caller.
use super::{Descriptors, FileResource};
use std::{collections::BTreeSet, fs::File, io, os::unix::fs::MetadataExt, sync::Arc};

pub(super) const SYSTEM: &[u8] = b"/data/system";
pub(super) const DEVICE_ROOT: &[u8] = b"/dev";
pub(super) const SYSTEM_UID: u32 = 1000;
const DIRECTORY_CLASS: u16 = 8;
pub(super) const FILE_CLASS: u16 = 6;
// Bit positions are the reference selinuxfs permission numbers minus one.
pub(super) const READ_OPEN_GETATTR: u32 = (1 << 1) | (1 << 18) | (1 << 4);
const SEARCH: u32 = 1 << 28;
const WATCH: u32 = 1 << 20;
pub(super) const WRITE: u32 = 1 << 2;
const CHANGE_NAMES: u32 = (1 << 25) | (1 << 26);
pub(super) const CHANGE_FILE: u32 = (1 << 3) | (1 << 5) | (1 << 11) | (1 << 13); // create, setattr, unlink, rename

/// The Android identity init, vold or apexd gives a directory before the guest
/// service that uses it starts. Children are always created by system_server.
struct Placement {
    label: &'static str,
    owner: (u32, u32),
    mode: u32,
}

const SYSTEM_DATA: Placement = Placement {
    label: "u:object_r:system_data_file:s0",
    owner: (SYSTEM_UID, SYSTEM_UID),
    mode: 0o40700,
};

const DEVICE: Placement = Placement {
    label: "u:object_r:device:s0",
    owner: (0, 0),
    mode: 0o40755,
};

/// State of an APEX module that runs inside system_server. Owner, mode and
/// label as the pinned reference lists them.
const MODULE_STATE: Placement = Placement {
    label: "u:object_r:apex_system_server_data_file:s0",
    owner: (0, SYSTEM_UID),
    mode: 0o40771,
};
/// What init, vold and apexd leave empty for system_server, beside `/data/system`.
const SERVER_STATE: [(&[u8], &Placement); 6] = [
    (b"/data/misc/apexdata/com.android.permission", &MODULE_STATE),
    (
        b"/data/misc_de/0/apexdata/com.android.permission",
        &MODULE_STATE,
    ),
    (b"/data/misc/critical-events", &SYSTEM_DATA),
    (b"/data/rollback", &SYSTEM_DATA),
    (b"/data/rollback-history", &SYSTEM_DATA),
    (b"/data/rollback-observer", &SYSTEM_DATA),
];

// system_server runs with umask 0077 in the reference.
const SERVER_UMASK: u32 = 0o077;

pub(super) struct PrivateDirectory {
    pub(super) entries: BTreeSet<Vec<u8>>,
    // Permission bits a new file never receives.
    umask: u32,
    // None grants immediate regular children. Explicit sets are confined to
    // a single projection within an otherwise read-only directory.
    allowed: Option<BTreeSet<Vec<u8>>>,
}

impl PrivateDirectory {
    fn accepts(&self, name: &[u8]) -> bool {
        self.allowed
            .as_ref()
            .is_none_or(|allowed| allowed.contains(name))
    }

    pub(super) fn enumerated(&self, path: &[u8]) -> bool {
        path == DEVICE_ROOT || self.allowed.is_none()
    }
}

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

    pub(super) fn publish_directory(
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

    fn place_directory(
        &mut self,
        path: &[u8],
        directory: File,
        children: Vec<(Vec<u8>, File)>,
        allowed: Option<BTreeSet<Vec<u8>>>,
        umask: u32,
        placement: &Placement,
    ) -> io::Result<()> {
        let denied = || io::Error::from(io::ErrorKind::PermissionDenied);
        if !super::exports::absolute(path)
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

fn errno(error: io::Error) -> i64 {
    match error.kind() {
        io::ErrorKind::PermissionDenied => -13,
        io::ErrorKind::AlreadyExists => -17,
        io::ErrorKind::NotFound => -2,
        io::ErrorKind::StorageFull => -28,
        io::ErrorKind::Interrupted => -4,
        _ => -5,
    }
}

impl Descriptors {
    pub(in crate::subsystems::linux) fn grants_directory_watch(&self, path: &[u8]) -> bool {
        // The user projection permits observing mutations of admitted names
        // only. notify_parent applies private_child before publishing an event.
        // This does not authorize getdents or a host directory watch.
        self.private_directories
            .get(path)
            .is_some_and(|d| d.enumerated(path) || path == super::protected::USER_STATE)
    }

    pub(in crate::subsystems::linux) fn device_root_inode(&self) -> Option<(u64, u64)> {
        self.by_path(DEVICE_ROOT)?.observed_inode
    }

    /// A negative decision only. Being listed as a file is never a grant
    /// to bind a socket, and an unprojected parent needs separate resolution.
    pub(in crate::subsystems::linux) fn excludes_private_name(&self, path: &[u8]) -> bool {
        if !super::exports::absolute(path) {
            return false;
        }
        let Some(slash) = path.iter().rposition(|&b| b == b'/') else {
            return false;
        };
        self.private_directories
            .get(&path[..slash])
            .is_some_and(|dir| !dir.accepts(&path[slash + 1..]))
    }

    pub(super) fn private_child<'a>(&self, path: &'a [u8]) -> Option<(&'a [u8], &'a [u8])> {
        let slash = path.iter().rposition(|&b| b == b'/')?;
        let parent = &path[..slash];
        self.private_directories
            .get(parent)
            .filter(|directory| directory.accepts(&path[slash + 1..]))
            .map(|_| (parent, &path[slash + 1..]))
    }

    pub(super) fn notify_parent(&self, path: &[u8], mask: u32, cookie: u32) {
        if let Some((parent, name)) = self.private_child(path)
            && let Some(key) = self.exports[parent].observed_inode
        {
            self.notify_observers(key, mask, name, cookie);
        }
    }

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
        use super::{Content, Descriptor, O_CLOEXEC, O_DIRECTORY, O_LARGEFILE, O_NOFOLLOW, O_PATH};
        use crate::subsystems::linux::inotify;
        const CREAT: u32 = 0x40;
        const EXCL: u32 = 0x80;
        const TRUNC: u32 = 0x200;
        if !super::exports::absolute(path) {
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
            if super::protected::verified_view(sealed, self.integrity.as_ref()).is_err() {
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
                != super::package_state::creation_label(path)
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

    pub(in crate::subsystems::linux) fn private_remove(
        &mut self,
        path: &[u8],
    ) -> Result<i64, crate::linux::Pending> {
        // StagingManager unlinks its last failure record even on directory
        // sessions without a metadata partition. Resolve absence from the
        // guest namespace only. A projected tree still needs a removal grant.
        if path.starts_with(b"/metadata/")
            && super::exports::absolute(path)
            && self.has_data_volume()
            && !self.has_path(b"/metadata")
            && !self.has_descendant(b"/metadata")
        {
            return Ok(-2);
        }
        let (parent, name) = self.private_child(path).ok_or(crate::linux::Pending(
            "unlinkat fora do diretório concedido",
        ))?;
        if !super::exports::absolute(path) {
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
        let pending_replacement = super::protected::recovered_by(path).is_some_and(|primary| {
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
        if !super::exports::absolute(old) || !super::exports::absolute(new) {
            return Ok(-13);
        }
        if new_name.len() > 255 {
            return Ok(-36);
        }
        if !self.exports.contains_key(old) {
            return Ok(-2);
        }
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
        if self.record_path(old) != self.record_path(new) {
            return Ok(-13);
        }
        if from != to
            && !self.exports.contains_key(new)
            && self.private_directories[to].entries.len() >= 1024
        {
            return Ok(-28);
        }
        if let Err(e) = crate::platforms::private_files::rename(
            &self.exports[from].file,
            old_name,
            &self.exports[to].file,
            new_name,
            replace && self.exports.contains_key(new),
        ) {
            return Ok(errno(e));
        }
        if old == new {
            return Ok(0);
        }
        if self.record_path(old)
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
                && matches!(&desc.content,super::Content::File(f) if f.observed_inode == key)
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
        if desc.status_flags & super::O_PATH != 0 {
            return Ok(-9);
        }
        if let Some(outcome) = self.volume_sync(fd) {
            return Ok(outcome);
        }
        let super::Content::File(resource) = &desc.content else {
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
        let super::Content::File(f) = &desc.content else {
            return -9;
        };
        if !f.private_regular() || f.sealed.is_some() || desc.status_flags & 3 == 0 {
            return -9;
        }
        // Bound session storage before growing a file through this interface.
        const MAX_FILE_SIZE: u64 = 1024 * 1024;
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

#[cfg(test)]
mod module_state_tests {
    use super::*;
    use std::{
        fs,
        os::unix::fs::{DirBuilderExt, PermissionsExt},
    };

    fn scratch() -> std::path::PathBuf {
        let mut random = [0; 8];
        crate::platforms::process::entropy(&mut random).unwrap();
        let root = std::env::temp_dir().join(format!(
            "aether-module-state-{:016x}",
            u64::from_ne_bytes(random)
        ));
        fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
        root
    }

    #[test]
    fn artd_only_reads_published_private_code_of_its_environment() {
        use crate::subsystems::android::inode::Identity;
        let root = scratch();
        let path =
            "app/~~GC8YovPtqOaL01m0FLLthg==/dev.aether.activityprobe-L31ae3fQw8Y_AODVFvO2lQ==";
        let parent = root.join(path);
        fs::create_dir_all(&parent).unwrap();
        let mut dir = parent.as_path();
        loop {
            Identity {
                uid: SYSTEM_UID,
                gid: SYSTEM_UID,
                mode: 0o771,
                label: if dir == root {
                    "u:object_r:system_data_root_file:s0"
                } else {
                    "u:object_r:apk_data_file:s0"
                }
                .into(),
            }
            .record(&File::open(dir).unwrap())
            .unwrap();
            if dir == root {
                break;
            }
            dir = dir.parent().unwrap();
        }
        let file = parent.join("base.apk");
        fs::write(&file, b"private code").unwrap();
        let mut identity = Identity {
            uid: SYSTEM_UID,
            gid: SYSTEM_UID,
            mode: 0o644,
            label: "u:object_r:apk_tmp_file:s0".into(),
        };
        let mut reader = Descriptors::new();
        reader.attach_test_apk_reader(File::open(&root).unwrap());
        let apk = format!("/data/{path}/base.apk");
        let apk = apk.as_bytes();
        identity.record(&File::open(&file).unwrap()).unwrap();
        assert_eq!(reader.volume_open(apk, 0, 0), Ok(Some(-13)));
        identity.label = "u:object_r:apk_data_file:s0".into();
        identity.record(&File::open(&file).unwrap()).unwrap();
        for name in [
            b"/data/app/vmdl42.tmp/base.apk".as_slice(),
            b"/data/system/packages.xml",
            b"/data/user/0/app/files",
        ] {
            assert_eq!(reader.volume_open(name, 0, 0), Ok(None));
        }
        for flags in [1, 2, 0o100, 0o1000] {
            assert_eq!(reader.volume_open(apk, flags, 0), Ok(Some(-13)));
        }
        let oat = format!("/data/{path}/oat");
        assert_eq!(
            reader.volume_make_directory(oat.as_bytes(), 0o777),
            Ok(Some(-13))
        );
        assert!(!parent.join("oat").exists());
        assert_eq!(reader.volume_open(oat.as_bytes(), 0, 0), Ok(None));
        assert_eq!(reader.volume_remove(apk, false), Ok(Some(-13)));
        let fd = reader.volume_open(apk, 0, 0).unwrap().unwrap() as i32;
        assert!(fd >= 0);
        assert_eq!(reader.volume_set_open_mode(fd, 0o777), Some(-13));
        assert!(reader.apk_snapshot(fd).is_ok());
        assert_eq!(reader.close(fd), 0);
        assert!(reader.apk_snapshot(fd).is_err());
        assert_eq!(fs::read(file).unwrap(), b"private code");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn app_volume_reaches_only_its_private_directories_with_app_credentials() {
        use crate::subsystems::android::inode::Identity;
        use std::os::unix::fs::PermissionsExt;
        let root = scratch();
        let label = "u:object_r:app_data_file:s0:c9,c256,c512,c768";
        for (name, gid, mode) in [
            ("ce", 10009, 0o700),
            ("de", 10009, 0o700),
            ("ce/cache", 20009, 0o2771),
        ] {
            let path = root.join(name);
            fs::create_dir(&path).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
            Identity {
                uid: 10009,
                gid,
                mode,
                label: label.into(),
            }
            .record(&File::open(path).unwrap())
            .unwrap();
        }
        let package = "dev.aether.probes.isolation";
        let session = |rights| {
            let mut table = Descriptors::new();
            table.attach_test_app_volume(
                File::open(root.join("ce")).unwrap(),
                File::open(root.join("de")).unwrap(),
                package,
                rights,
            );
            table
        };
        let table = session(u32::MAX);
        let identity = |name: &str| Identity::of(&File::open(root.join(name)).unwrap()).unwrap();
        let files = b"/data/user/0/dev.aether.probes.isolation/files";
        assert_eq!(table.volume_make_directory(files, 0o771), Ok(Some(0)));
        let made = identity("ce/files");
        // Zygote gives apps umask 077. ContextImpl chmods after mkdir.
        assert_eq!((made.uid, made.gid, made.mode), (10009, 10009, 0o700));
        assert_eq!(made.label, label);
        assert_eq!(
            table.volume_make_directory(b"/data/data/dev.aether.probes.isolation/files", 0o771),
            Ok(Some(-17))
        );
        assert_eq!(
            table.volume_make_directory(b"/data/user/0/dev.aether.probes.isolation/cache/x", 0o771),
            Ok(Some(0))
        );
        assert_eq!(identity("ce/cache/x").gid, 20009);
        assert_eq!(
            table
                .volume_make_directory(b"/data/user_de/0/dev.aether.probes.isolation/files", 0o771),
            Ok(Some(0))
        );
        assert!(root.join("de/files").is_dir());
        // Other packages, the package directory itself and the rest of /data
        // are not this volume's to answer.
        for outside in [
            b"/data/user/0/dev.aether.other/files".as_slice(),
            b"/data/user/0/dev.aether.probes.isolation",
            b"/data/user/0/dev.aether.probes.isolationx/files",
            b"/data/system/files",
        ] {
            assert_eq!(table.volume_make_directory(outside, 0o771), Ok(None));
        }
        assert!(
            table
                .volume_make_directory(b"/data/user/0/dev.aether.probes.isolation/../other", 0o771)
                .is_err()
        );
        let mut table = table;
        let created = table
            .volume_open(
                b"/data/user/0/dev.aether.probes.isolation/files/a",
                0o101,
                0o600,
            )
            .unwrap()
            .unwrap();
        assert!(created >= 0);
        assert_eq!(identity("ce/files/a").uid, 10009);
        // The policy still decides: no dir:create, no new directory.
        assert_eq!(
            session(!(1 << 3))
                .volume_make_directory(b"/data/user/0/dev.aether.probes.isolation/files/b", 0o771),
            Ok(Some(-13))
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn app_wal_index_maps_shared_regions_of_its_own_private_shm_only() {
        use crate::subsystems::android::inode::Identity;
        use crate::subsystems::linux::memory::AddressSpace;
        use std::os::unix::fs::{FileExt, PermissionsExt};
        let root = scratch();
        for name in ["ce", "de"] {
            let path = root.join(name);
            fs::create_dir(&path).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
            Identity {
                uid: 10009,
                gid: 10009,
                mode: 0o700,
                label: "u:object_r:app_data_file:s0:c9,c256,c512,c768".into(),
            }
            .record(&File::open(path).unwrap())
            .unwrap();
        }
        let mut table = Descriptors::new();
        table.attach_test_app_volume(
            File::open(root.join("ce")).unwrap(),
            File::open(root.join("de")).unwrap(),
            "dev.aether.probes.isolation",
            u32::MAX,
        );
        let base = b"/data/user/0/dev.aether.probes.isolation/databases";
        assert_eq!(table.volume_make_directory(base, 0o771), Ok(Some(0)));
        let path = |name: &str| [base.as_slice(), b"/", name.as_bytes()].concat();
        let open = |table: &mut Descriptors, name: &str, flags: u32| {
            table
                .volume_open(&path(name), flags, 0o600)
                .unwrap()
                .unwrap() as i32
        };
        let fd = open(&mut table, "a.db-shm", 0x42);
        assert_eq!(table.volume_truncate(fd, 65536), Some(0));
        // A path below an open directory is the same absolute path. Only an
        // open directory has children. A leading `..` is the directory above.
        let folder = table.volume_open(base, 0x4000, 0).unwrap().unwrap() as i32;
        let child = |fd, name: &[u8]| table.directory_child(fd, name);
        assert_eq!(child(folder, b"./x//y"), Ok(Ok(path("x/y"))));
        assert_eq!(child(folder, b"."), Ok(Ok(base.to_vec())));
        let above = b"/data/user/0/dev.aether.probes.isolation";
        assert_eq!(child(folder, b".."), Ok(Ok(above.to_vec())));
        let sibling = [above.as_slice(), b"/shared_prefs"].concat();
        assert_eq!(child(folder, b".././shared_prefs"), Ok(Ok(sibling)));
        assert_eq!(
            child(folder, b"../../../../../../x"),
            Ok(Ok(b"/x".to_vec()))
        );
        assert!(child(folder, b"x/../y").is_err());
        assert_eq!(child(fd, b"x"), Ok(Err(-20)));
        assert_eq!(child(4000, b"x"), Ok(Err(-9)));
        let mut space = AddressSpace::new();
        let mut map =
            |table: &Descriptors, len: u64, prot: u64, flags: u64, fd: i32, offset: u64| {
                space
                    .map([0, len, prot, flags, fd as u64, offset], |n| {
                        table.mapping_source(n)
                    })
                    .unwrap()
            };
        // One 32 KiB region at a time, inside the file, read-write and shared.
        assert_eq!(map(&table, 32768, 3, 1, fd, 65536), -22);
        assert_eq!(map(&table, 16384, 3, 1, fd, 0), -22);
        assert_eq!(map(&table, 32768, 3, 1, fd, 16384), -22);
        assert_eq!(map(&table, 32768, 3, 2, fd, 0), -13);
        assert_eq!(map(&table, 32768, 1, 1, fd, 0), -13);
        let first = map(&table, 32768, 3, 1, fd, 0);
        let second = map(&table, 32768, 3, 1, fd, 32768);
        assert!(first > 0 && second > 0);
        // A separate process opens the same credential directory independently.
        // An unrelated WAL can be mapped, but the same inode remains pinned.
        let mut peer = Descriptors::new();
        peer.attach_test_app_volume(
            File::open(root.join("ce")).unwrap(),
            File::open(root.join("de")).unwrap(),
            "dev.aether.probes.isolation",
            u32::MAX,
        );
        let other = open(&mut peer, "peer.db-shm", 0x42);
        assert_eq!(peer.volume_truncate(other, 32768), Some(0));
        let independent = map(&peer, 32768, 3, 1, other, 0);
        assert!(independent > 0);
        let same = open(&mut peer, "a.db-shm", 2);
        assert_eq!(map(&peer, 32768, 3, 1, same, 0), -9);
        assert_eq!(peer.volume_truncate(same, 0), Some(-16));
        assert_eq!(peer.volume_open(&path("a.db-shm"), 0x202, 0), Ok(Some(-16)));
        let internal = b"/data/user/0/dev.aether.probes.isolation/.aether-wal-locks==deleted==";
        assert!(matches!(peer.volume_open(internal, 2, 0), Ok(Some(errno)) if errno < 0));
        assert_eq!(
            peer.volume_rename(&path("a.db-shm"), &path("moved"), false),
            Ok(Some(0))
        );
        assert_eq!(peer.volume_open(&path("moved"), 0x202, 0), Ok(Some(-16)));
        assert_eq!(
            peer.volume_rename(&path("moved"), &path("a.db-shm"), false),
            Ok(Some(0))
        );
        // SAFETY: both ranges are live 32 KiB read-write mappings owned by space.
        unsafe {
            *(first as *mut u8).add(7) = 0x5a;
            *(second as *mut u8).add(9) = 0xa5;
        }
        let host = File::open(root.join("ce/databases/a.db-shm")).unwrap();
        let mut byte = [0u8];
        host.read_exact_at(&mut byte, 7).unwrap();
        assert_eq!(byte[0], 0x5a);
        host.read_exact_at(&mut byte, 32768 + 9).unwrap();
        assert_eq!(byte[0], 0xa5);
        // No shrinking below a mapped view, through either way to truncate.
        assert_eq!(table.volume_truncate(fd, 32768), Some(-16));
        assert_eq!(
            table.volume_open(&path("a.db-shm"), 0x202, 0),
            Ok(Some(-16))
        );
        assert_eq!(space.munmap([first as u64, 32768, 0, 0, 0, 0]), Ok(0));
        assert_eq!(table.volume_truncate(fd, 32768), Some(-16));
        assert_eq!(peer.volume_truncate(same, 0), Some(-16));
        assert_eq!(space.munmap([second as u64, 32768, 0, 0, 0, 0]), Ok(0));
        // A child of another test has a copy of the pin from its fork until
        // it runs its program.
        let limit = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let mut settles = |done: &mut dyn FnMut() -> bool| {
            while !done() {
                assert!(std::time::Instant::now() < limit, "the pin stays");
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        };
        settles(&mut || peer.mapping_source(same).is_some());
        assert_eq!(space.munmap([independent as u64, 32768, 0, 0, 0, 0]), Ok(0));
        settles(&mut || table.volume_truncate(fd, 0) == Some(0));
        // These rules belong to the *-shm sidecar, opened read-write.
        settles(&mut || table.volume_truncate(fd, 32768) == Some(0));
        let read_only = open(&mut table, "a.db-shm", 0);
        assert!(table.mapping_source(read_only).is_none());
        let big = open(&mut table, "b.db-shm", 0x42);
        assert_eq!(table.volume_truncate(big, 65 * 32768), Some(0));
        assert!(table.mapping_source(big).is_none());
        let short = open(&mut table, "c.db-shm", 0x42);
        assert_eq!(table.volume_truncate(short, 16384), Some(0));
        assert!(table.mapping_source(short).is_none());
        drop(table);
        assert!(peer.mapping_source(other).is_some());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn apk_label_comes_from_private_inode_and_requires_getattr() {
        let root = scratch();
        let label = "u:object_r:apk_data_file:s0";
        for name in ["", "app", "app/vmdl1.tmp"] {
            let path = root.join(name);
            if !name.is_empty() {
                fs::create_dir(&path).unwrap();
            }
            crate::subsystems::android::inode::Identity {
                uid: SYSTEM_UID,
                gid: SYSTEM_UID,
                mode: 0o771,
                label: if name.is_empty() {
                    SYSTEM_DATA.label
                } else {
                    label
                }
                .into(),
            }
            .record(&File::open(path).unwrap())
            .unwrap();
        }
        std::os::unix::fs::symlink("vmdl1.tmp", root.join("app/link")).unwrap();
        let path = b"/data/app/vmdl1.tmp";
        let session = |rights| {
            let mut table = Descriptors::new();
            table.attach_test_volume(File::open(&root).unwrap(), rights);
            table
        };
        let table = session(u32::MAX);
        assert_eq!(
            table.apk_label(path).unwrap().unwrap(),
            format!("{label}\0").as_bytes()
        );
        assert_eq!(table.apk_label(b"/data/app/link").unwrap(), Err(-40));
        assert_eq!(table.apk_label(b"/data/app/absent").unwrap(), Err(-2));
        assert!(table.apk_label(b"/data/app/../system").is_err());
        assert!(table.apk_label(b"/data/app-private/file").is_err());
        assert_eq!(session(!(1 << 4)).apk_label(path).unwrap(), Err(-13));
        let target = b"u:object_r:apk_tmp_file:s0\0";
        for bit in [7, 8] {
            assert_eq!(session(!(1 << bit)).label_apk_stage(path, target), Ok(-13));
        }
        assert_eq!(
            table.label_apk_stage(path, b"u:object_r:system_data_file:s0\0"),
            Ok(-13)
        );
        assert_eq!(
            table.label_apk_stage(b"/data/app/vmdl1.tmp/other", target),
            Ok(-13)
        );
        assert_eq!(table.label_apk_stage(path, target), Ok(0));
        assert_eq!(session(u32::MAX).apk_label(path).unwrap().unwrap(), target);
        assert_eq!(table.label_apk_stage(path, target), Ok(-13));
        let mut table = table;
        let outer = b"/data/app/~~GC8YovPtqOaL01m0FLLthg==";
        let package = [
            outer.as_slice(),
            b"/dev.aether.activityprobe-L31ae3fQw8Y_AODVFvO2lQ==",
        ]
        .concat();
        let apk = [package.as_slice(), b"/base.apk"].concat();
        let data = b"u:object_r:apk_data_file:s0\0";
        let writer = table
            .volume_open(b"/data/app/vmdl1.tmp/base.apk", 0o101, 0o644)
            .unwrap()
            .unwrap() as i32;
        assert!(writer >= 0);
        assert_eq!(table.close(writer), 0);
        assert_eq!(table.label_apk_stage(path, data), Ok(-13));
        assert_eq!(table.volume_make_directory(outer, 0o771), Ok(Some(0)));
        assert_eq!(table.volume_rename(path, &package, false), Ok(Some(0)));
        let fd = table.volume_open(&package, 0, 0).unwrap().unwrap() as i32;
        assert!(fd >= 0);
        assert!(table.apk_child_status(fd, b"../base.apk").is_err());
        assert!(matches!(
            table.apk_child_status(-1, b"base.apk"),
            Ok(Err(-9))
        ));
        assert_eq!(table.label_apk_stage(&apk, data), Ok(-13));
        for bit in [7, 8] {
            assert_eq!(
                session(!(1 << bit)).label_apk_stage(&package, data),
                Ok(-13)
            );
        }
        assert_eq!(table.label_apk_stage(&package, data), Ok(0));
        for bit in [7, 8] {
            assert_eq!(session(!(1 << bit)).label_apk_stage(&apk, data), Ok(-13));
        }
        assert_eq!(table.label_apk_stage(&apk, data), Ok(0));
        assert_eq!(table.label_apk_stage(&apk, target), Ok(-13));
        assert_eq!(session(u32::MAX).apk_label(&apk).unwrap().unwrap(), data);
        let read = table.volume_open(&apk, 0, 0).unwrap().unwrap() as i32;
        assert!(table.apk_snapshot(read).is_ok());
        assert_eq!(table.close(read), 0);
        let mut denied = session(!(1 << 10));
        let read = denied.volume_open(&apk, 0, 0).unwrap().unwrap() as i32;
        assert!(matches!(denied.apk_snapshot(read), Err(-13)));
        assert_eq!(denied.close(read), 0);
        let child = table.apk_child_status(fd, b"base.apk").unwrap().unwrap();
        assert_eq!(child.owner, (SYSTEM_UID, SYSTEM_UID));
        assert_eq!(table.volume_rename(&package, path, false), Ok(Some(0)));
        assert_eq!(table.volume_make_directory(&package, 0o771), Ok(Some(0)));
        assert!(table.apk_child_status(fd, b"base.apk").unwrap().is_ok());
        assert_eq!(table.close(fd), 0);
        assert!(matches!(
            table.apk_child_status(fd, b"base.apk"),
            Ok(Err(-9))
        ));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn stage_reservation_is_physical_and_never_truncates_existing_data() {
        use std::os::unix::fs::MetadataExt;
        let root = scratch();
        for sub in ["", "app", "app/vmdl1.tmp"] {
            let path = root.join(sub);
            if !sub.is_empty() {
                fs::create_dir(&path).unwrap();
            }
            crate::subsystems::android::inode::Identity {
                uid: SYSTEM_UID,
                gid: SYSTEM_UID,
                mode: 0o771,
                label: match sub {
                    "" => SYSTEM_DATA.label,
                    "app" => "u:object_r:apk_data_file:s0",
                    _ => "u:object_r:apk_tmp_file:s0",
                }
                .into(),
            }
            .record(&File::open(path).unwrap())
            .unwrap();
        }
        let mut table = Descriptors::new();
        table.attach_test_volume(File::open(&root).unwrap(), u32::MAX);
        let path = b"/data/app/vmdl1.tmp/base.apk";
        let fd = table.volume_open(path, 0x41, 0o644).unwrap().unwrap() as i32;
        assert!(fd >= 3);
        assert_eq!(table.allocate_stage(fd, 0, 0, 0), -22);
        assert_eq!(table.allocate_stage(fd, 0, 0, 1 << 31), -27);
        assert_eq!(table.allocate_stage(fd, 0, 1, 123), -95);
        assert_eq!(table.allocate_stage(fd, 0, 0, 12690), 0);
        let file = root.join("app/vmdl1.tmp/base.apk");
        let meta = fs::metadata(&file).unwrap();
        assert_eq!(meta.len(), 12690);
        assert!(meta.blocks() * 512 >= 12690);
        let input = root.join("signed");
        fs::write(&input, b"apk").unwrap();
        let source = table
            .publish_transferred(vec![File::open(&input).unwrap()], true)
            .unwrap()[0];
        assert_eq!(table.sendfile(fd, source, None, 2), Ok(2));
        assert_eq!(table.sendfile(fd, source, None, 32), Ok(1));
        assert_eq!(table.sendfile(fd, source, None, 32), Ok(0));
        // Explicit offset reads without altering the source stream position.
        assert_eq!(table.sendfile(fd, source, Some(1), 2), Ok(2));
        assert_eq!(table.sendfile(fd, source, None, 32), Ok(0));
        let alias = table
            .publish_transferred(vec![File::open(&file).unwrap()], true)
            .unwrap()[0];
        assert_eq!(table.sendfile(fd, alias, None, 1), Ok(-22));
        assert!(table.sendfile(source, fd, None, 1).is_err());
        assert_eq!(table.allocate_stage(fd, 0, 0, 1), -95);
        assert_eq!(table.close(fd), 0);
        assert_eq!(&fs::read(&file).unwrap()[..5], b"apkpk");
        let read = table.volume_open(path, 0, 0).unwrap().unwrap() as i32;
        assert_eq!(table.allocate_stage(read, 0, 0, 64), -9);
        let mut denied = Descriptors::new();
        denied.attach_test_volume(File::open(&root).unwrap(), !(1 << 10)); // no file:map
        let untrusted = denied.volume_open(path, 0, 0).unwrap().unwrap() as i32;
        assert!(untrusted >= 3);
        assert!(matches!(denied.apk_snapshot(untrusted), Err(-13)));
        let writer = table.volume_open(path, 1, 0).unwrap().unwrap() as i32;
        assert!(matches!(table.apk_snapshot(writer), Err(-13)));
        assert_eq!(table.close(writer), 0);
        let mut space = crate::subsystems::linux::memory::AddressSpace::new();
        let mut map = |length, prot, flags| {
            space.map([0, length, prot, flags, read as u64, 0], |fd| {
                table.mapping_source(fd)
            })
        };
        assert_eq!(map(12691, 1, 1), Ok(-22));
        assert_eq!(map(12690, 3, 1), Ok(-13));
        assert_eq!(map(12690, 5, 1), Ok(-13));
        assert_eq!(map(12690, 1, 0x11), Ok(-13));
        assert_eq!(map(12690, 3, 0x8001), Ok(-13));
        assert_eq!(map(12690, 1, 0x8002), Ok(-13));
        let populated = map(8192, 1, 0x8001).unwrap();
        assert!(populated > 0);
        let addr = map(12690, 1, 1).unwrap();
        assert!(addr > 0);
        let addr = addr as u64;
        assert_eq!(space.mprotect([addr, 12690, 3, 0, 0, 0]), Ok(-13));
        assert_eq!(space.mprotect([addr, 12690, 5, 0, 0, 0]), Ok(-13));
        File::create(&file).unwrap();
        let mut prefix = [0; 3];
        assert!(crate::platforms::memory::copy::read(
            addr as usize,
            &mut prefix
        ));
        assert_eq!(&prefix, b"apk");
        assert_eq!(space.munmap([populated as u64, 8192, 0, 0, 0, 0]), Ok(0));
        assert_eq!(space.munmap([addr, 12690, 0, 0, 0, 0]), Ok(0));
        assert_eq!(fs::read_dir(&root).unwrap().count(), 2);

        let other = table
            .volume_open(b"/data/app/other", 0x41, 0o644)
            .unwrap()
            .unwrap() as i32;
        assert_eq!(table.allocate_stage(other, 0, 0, 64), -13);
        assert_eq!(table.sendfile(other, source, None, 1), Ok(-13));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn user_serial_is_create_only_persistent_and_scoped_to_volume() {
        let roots = [scratch(), scratch()];
        let session = |root: &std::path::Path, rights| {
            let mut table = Descriptors::new();
            table.attach_test_volume(File::open(root).unwrap(), rights);
            table
        };
        for root in &roots {
            fs::create_dir(root.join("data")).unwrap();
            for dir in [root.clone(), root.join("data")] {
                crate::subsystems::android::inode::Identity {
                    uid: SYSTEM_UID,
                    gid: SYSTEM_UID,
                    mode: 0o700,
                    label: SYSTEM_DATA.label.into(),
                }
                .record(&File::open(dir).unwrap())
                .unwrap();
            }
        }
        let path = b"/data/user/0";
        let table = session(&roots[0], u32::MAX);
        let absent = table.volume_user_serial(path, None).unwrap().unwrap_err();
        assert_eq!(absent, -61);
        assert!(
            table
                .volume_user_serial(b"/data/data", Some(b"42"))
                .is_err()
        );
        assert!(
            table
                .volume_user_serial(b"/data/user/0/../0", None)
                .is_err()
        );
        assert!(Descriptors::new().volume_user_serial(path, None).is_err());
        let denied = session(&roots[0], !(1 << 5));
        assert_eq!(denied.volume_user_serial(path, Some(b"42")), Ok(Err(-13)));
        assert_eq!(table.volume_user_serial(path, Some(b"42")), Ok(Ok(vec![])));
        let duplicate = table
            .volume_user_serial(path, Some(b"43"))
            .unwrap()
            .unwrap_err();
        assert_eq!(duplicate, -17);
        drop(table);
        let reopened = session(&roots[0], u32::MAX);
        let value = reopened.volume_user_serial(path, None).unwrap().unwrap();
        assert_eq!(value, b"42");
        println!(
            "user.serial absent={absent} duplicate={duplicate} serial={}",
            std::str::from_utf8(&value).unwrap()
        );
        let denied = session(&roots[0], !(1 << 4));
        assert_eq!(denied.volume_user_serial(path, None), Ok(Err(-13)));
        let other = session(&roots[1], u32::MAX);
        assert_eq!(other.volume_user_serial(path, None), Ok(Err(-61)));
        for root in roots {
            fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn unlink_checks_metadata_projection_without_granting_removal() {
        let root = scratch();
        let path = b"/metadata/staged-install/failure_reason.txt";
        let mut table = Descriptors::new();
        assert!(table.private_remove(path).is_err());
        let directory = File::open(&root).unwrap();
        crate::subsystems::android::inode::Identity {
            uid: SYSTEM_UID,
            gid: SYSTEM_UID,
            mode: 0o700,
            label: SYSTEM_DATA.label.into(),
        }
        .record(&directory)
        .unwrap();
        table.attach_test_volume(directory, u32::MAX);
        assert_eq!(table.private_remove(path), Ok(-2));
        assert!(table.private_remove(b"/metadata/../data/x").is_err());
        assert!(table.private_remove(b"/metadata2/x").is_err());
        let record = root.join("record");
        fs::write(&record, b"failure").unwrap();
        table
            .publish(path, File::open(&record).unwrap(), None)
            .unwrap();
        assert!(table.private_remove(path).is_err());
        assert_eq!(fs::read(&record).unwrap(), b"failure");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn utimensat_job_directory_keeps_children_and_checks_ownership_and_type() {
        use crate::subsystems::android::inode::Identity;
        use std::{
            os::unix::fs::MetadataExt,
            time::{Duration, UNIX_EPOCH},
        };
        let root = scratch();
        let system = root.join("system");
        let job = system.join("job");
        fs::create_dir_all(&job).unwrap();
        let mut owner = Identity {
            uid: SYSTEM_UID,
            gid: SYSTEM_UID,
            mode: 0o700,
            label: SYSTEM_DATA.label.into(),
        };
        for dir in [&root, &system, &job] {
            owner.record(&File::open(dir).unwrap()).unwrap();
        }
        let session = |rights| {
            let mut table = Descriptors::new();
            table.attach_test_volume(File::open(&root).unwrap(), rights);
            table
        };
        let table = session(u32::MAX);
        let path = b"/data/system/job";
        let child = job.join("jobs_1000.xml");
        fs::write(&child, b"preserve").unwrap();
        let times = fs::FileTimes::new()
            .set_accessed(UNIX_EPOCH + Duration::new(1700000000, 123456000))
            .set_modified(UNIX_EPOCH + Duration::new(1700000001, 789000000));
        assert_eq!(table.volume_set_times(path, times), Ok(0));
        let meta = fs::metadata(&job).unwrap();
        assert_eq!((meta.atime(), meta.atime_nsec()), (1700000000, 123456000));
        assert_eq!((meta.mtime(), meta.mtime_nsec()), (1700000001, 789000000));
        assert_eq!(fs::read(&child).unwrap(), b"preserve");
        assert!(
            table
                .volume_set_times(b"/data/system/job/jobs_1000.xml", times)
                .is_err()
        );
        assert_eq!(session(SEARCH).volume_set_times(path, times), Ok(-13));
        owner.uid += 1;
        owner.record(&File::open(&job).unwrap()).unwrap();
        assert_eq!(table.volume_set_times(path, times), Ok(-1));
        let moved = system.join("moved");
        fs::rename(&job, &moved).unwrap();
        std::os::unix::fs::symlink(&moved, &job).unwrap();
        assert_eq!(table.volume_set_times(path, times), Ok(-40));
        fs::remove_file(&job).unwrap();
        owner.record(&File::create_new(&job).unwrap()).unwrap();
        assert_eq!(table.volume_set_times(path, times), Ok(-20));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn utimensat_requires_owned_single_link_maintenance_record_and_setattr() {
        use crate::subsystems::android::inode::Identity;
        use std::{
            os::unix::fs::MetadataExt,
            time::{Duration, UNIX_EPOCH},
        };
        let root = scratch();
        let system = root.join("system");
        fs::create_dir(&system).unwrap();
        let mut identity = Identity {
            uid: SYSTEM_UID,
            gid: SYSTEM_UID,
            mode: 0o700,
            label: SYSTEM_DATA.label.into(),
        };
        for dir in [&root, &system] {
            identity.record(&File::open(dir).unwrap()).unwrap();
        }
        let session = |rights| {
            let mut table = Descriptors::new();
            table.attach_test_volume(File::open(&root).unwrap(), rights);
            table
        };
        let table = session(u32::MAX);
        let path = b"/data/system/last-fstrim";
        let times = fs::FileTimes::new()
            .set_accessed(UNIX_EPOCH + Duration::new(1700000000, 123456000))
            .set_modified(UNIX_EPOCH + Duration::new(1700000001, 789000000));
        assert_eq!(table.volume_set_times(path, times), Ok(-2));
        let name = system.join("last-fstrim");
        let file = File::create_new(&name).unwrap();
        identity.mode = 0o600;
        identity.record(&file).unwrap();
        assert_eq!(table.volume_set_times(path, times), Ok(0));
        let before = file.metadata().unwrap();
        assert_eq!(
            (before.atime(), before.atime_nsec()),
            (1700000000, 123456000)
        );
        assert_eq!(
            (before.mtime(), before.mtime_nsec()),
            (1700000001, 789000000)
        );
        let change = fs::FileTimes::new().set_modified(UNIX_EPOCH);
        assert!(
            table
                .volume_set_times(b"/data/system/other", change)
                .is_err()
        );
        assert_eq!(session(SEARCH).volume_set_times(path, change), Ok(-13));
        identity.uid += 1;
        identity.record(&file).unwrap();
        assert_eq!(table.volume_set_times(path, change), Ok(-1));
        identity.uid -= 1;
        identity.record(&file).unwrap();
        let alias = system.join("alias");
        fs::hard_link(&name, &alias).unwrap();
        assert_eq!(table.volume_set_times(path, change), Ok(-13));
        fs::remove_file(&name).unwrap();
        std::os::unix::fs::symlink(&alias, &name).unwrap();
        assert_eq!(table.volume_set_times(path, change), Ok(-40));
        assert_eq!(
            file.metadata().unwrap().modified().unwrap(),
            before.modified().unwrap()
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn user_watch_does_not_grant_listing_or_unprojected_names() {
        use super::super::protected::{USER_STATE, record_names};
        let root = scratch();
        let mut table = Descriptors::new();
        assert!(!table.grants_directory_watch(USER_STATE));
        table
            .place_directory(
                USER_STATE,
                File::open(&root).unwrap(),
                vec![],
                Some(record_names(USER_STATE)),
                SERVER_UMASK,
                &SYSTEM_DATA,
            )
            .unwrap();
        use crate::subsystems::linux::inotify::{DELETE, Observer};
        let inode = table.by_path(USER_STATE).unwrap().observed_inode.unwrap();
        let fd = table
            .publish_observer(Observer::watching_directory(inode), 0)
            .unwrap();
        let watcher = table.observer(fd).unwrap();
        table.notify_parent(b"/data/system/users/0/wallpaper", DELETE, 0);
        table.notify_parent(b"/data/system/users/1/package-restrictions.xml", DELETE, 0);
        assert_eq!(watcher.available(), 0);
        table.notify_parent(b"/data/system/users/0/package-restrictions.xml", DELETE, 0);
        assert_eq!(watcher.available(), 48);
        assert_eq!(table.close(fd), 0);
        assert!(table.grants_directory_watch(USER_STATE));
        assert!(!table.private_directories[USER_STATE].enumerated(USER_STATE));
        assert!(!table.grants_directory_watch(b"/data/system/users/1"));
        assert!(
            table
                .private_child(b"/data/system/users/0/package-restrictions.xml")
                .is_some()
        );
        assert!(
            table
                .private_child(b"/data/system/users/0/wallpaper")
                .is_none()
        );
        fs::remove_dir(root).unwrap();
    }

    const INDEX: &[u8] = b"/data/system/recoverablekeystore.db-shm";

    #[test]
    fn recovery_index_coordinates_live_sqlite_clients() {
        use crate::platforms::private_files::{LockKind, RecordLock};
        use crate::subsystems::linux::memory::AddressSpace;
        use std::{
            io::{BufRead, BufReader, Write},
            os::{fd::OwnedFd, unix::net::UnixStream},
            path::PathBuf,
            process::{Child, Stdio},
            time::Duration,
        };

        struct Directory(PathBuf);
        impl Drop for Directory {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        struct Client(Child, BufReader<UnixStream>);
        impl Client {
            fn query(&mut self, sql: &str) -> String {
                // The answer synchronizes the two transactions without sleeps.
                writeln!(
                    self.0.stdin.as_mut().unwrap(),
                    "{sql}\n.print END\n.output stdout"
                )
                .unwrap();
                let mut output = String::new();
                loop {
                    let mut line = String::new();
                    assert_ne!(self.1.read_line(&mut line).unwrap(), 0, "{sql}");
                    if line == "END\n" {
                        return output.trim_end().to_owned();
                    }
                    output.push_str(&line);
                }
            }
            fn finish(mut self) {
                drop(self.0.stdin.take());
                assert!(self.0.wait().unwrap().success());
            }
        }
        impl Drop for Client {
            fn drop(&mut self) {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }

        let (root, mut table, fd) = recovery_volume();
        let dir = Directory(root);
        let open = || {
            let (input, output) = UnixStream::pair().unwrap();
            input
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let child = crate::platforms::process::sealed("/usr/bin/sqlite3")
                .args(["-batch", "-bail", "-init", "/dev/null"])
                .arg(dir.0.join("system/recoverablekeystore.db"))
                .stdin(Stdio::piped())
                .stdout(Stdio::from(OwnedFd::from(output)))
                .spawn()
                .unwrap();
            Client(child, BufReader::new(input))
        };
        let mut writer = open();
        assert_eq!(writer.query("PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0; CREATE TABLE t(n INTEGER); INSERT INTO t VALUES(41);"), "wal\n0");
        let mut reader = open();
        assert_eq!(reader.query("BEGIN; SELECT n FROM t;"), "41");
        let mut space = AddressSpace::new();
        let addr = space
            .map([0, 32768, 3, 1, fd as u64, 0], |n| table.mapping_source(n))
            .unwrap();
        assert!(addr > 0);
        let lock = RecordLock {
            kind: LockKind::Exclusive,
            whence: 0,
            start: 120,
            length: 1,
            pid: 0,
        };
        assert_eq!(writer.query("BEGIN IMMEDIATE; UPDATE t SET n=42;"), "");
        let owner = table.volume_lock(fd, lock, true).unwrap().unwrap();
        assert_eq!(owner.kind, LockKind::Exclusive);
        assert_eq!(owner.pid as u32, writer.0.id());
        assert!(matches!(
            table.volume_lock(fd, lock, false),
            Some(Err(-11 | -13))
        ));
        assert_eq!(reader.query("SELECT n FROM t;"), "41");
        assert_eq!(writer.query("COMMIT;"), "");
        assert_eq!(reader.query("SELECT n FROM t;"), "41");
        assert!(
            writer
                .query("PRAGMA wal_checkpoint(TRUNCATE);")
                .starts_with("1|")
        );
        assert_eq!(reader.query("COMMIT; SELECT n FROM t;"), "42");
        table.volume_lock(fd, lock, false).unwrap().unwrap();
        assert!(
            writer
                .query("PRAGMA wal_checkpoint(TRUNCATE);")
                .starts_with("1|")
        );
        assert_eq!(table.volume_truncate(fd, 0), Some(-16));
        assert_eq!(table.close(fd), 0);
        assert_eq!(writer.query("PRAGMA wal_checkpoint(TRUNCATE);"), "0|0|0");
        let mut next = Descriptors::new();
        next.attach_test_volume(File::open(&dir.0).unwrap(), u32::MAX);
        drop(table);
        assert!(next.grant_recovery_index().is_err());
        assert_eq!(space.munmap([addr as u64, 32768, 0, 0, 0, 0]), Ok(0));
        next.grant_recovery_index().unwrap();
        reader.finish();
        writer.finish();
        let mut reopened = open();
        assert_eq!(
            reopened.query("PRAGMA integrity_check; SELECT n FROM t;"),
            "ok\n42"
        );
        reopened.finish();
    }

    fn recovery_volume() -> (std::path::PathBuf, Descriptors, i32) {
        let root = scratch();
        let system = root.join("system");
        fs::create_dir(&system).unwrap();
        for path in [&root, &system] {
            crate::subsystems::android::inode::Identity {
                uid: SYSTEM_UID,
                gid: SYSTEM_UID,
                mode: 0o771,
                label: SYSTEM_DATA.label.into(),
            }
            .record(&File::open(path).unwrap())
            .unwrap();
        }
        let mut table = Descriptors::new();
        table.attach_test_volume(File::open(&root).unwrap(), u32::MAX);
        let fd = table.volume_open(INDEX, 0x42, 0o600).unwrap().unwrap() as i32;
        assert!(fd >= 3);
        assert_eq!(table.volume_truncate(fd, 32768), Some(0));
        table.grant_recovery_index().unwrap();
        (root, table, fd)
    }

    const DIR: &str = "system_ce/0/appsearch/icing/document_dir/uri_mapper";

    fn search_volume() -> (std::path::PathBuf, Descriptors, i32) {
        search_volume_for(DIR)
    }

    fn search_volume_for(dir: &str) -> (std::path::PathBuf, Descriptors, i32) {
        let (root, table, wal) = recovery_volume();
        let mut path = root.clone();
        for component in dir.split('/') {
            path.push(component);
            fs::create_dir(&path).unwrap();
            crate::subsystems::android::inode::Identity {
                uid: SYSTEM_UID,
                gid: SYSTEM_UID,
                mode: 0o700,
                label: SYSTEM_DATA.label.into(),
            }
            .record(&File::open(&path).unwrap())
            .unwrap();
        }
        (root, table, wal)
    }

    #[test]
    fn volume_append_tracks_file_end_independently_of_the_cursor() {
        let (root, mut table, _) = recovery_volume();
        let name = b"/data/system/append-test";
        let fd = table.volume_open(name, 0x442, 0o600).unwrap().unwrap() as i32;
        let other = table.volume_open(name, 2, 0).unwrap().unwrap() as i32;
        assert!(fd >= 3 && other >= 3);
        assert_eq!(table.volume_write(other, b"ab", None), Some(2));
        assert_eq!(table.seek(fd, 0, 1), Ok(0));
        assert_eq!(table.volume_write(fd, b"c", Some(0)), Some(1));
        assert_eq!(table.seek(fd, 0, 1), Ok(0));
        let path = root.join("system/append-test");
        assert_eq!(fs::read(&path).unwrap(), b"abc");
        // Seeking past the limit does not grow a file. O_APPEND still
        // targets EOF while a regular write must fail at this offset.
        let beyond = (1 << 30) + 1;
        for descriptor in [fd, other] {
            assert_eq!(table.seek(descriptor, beyond, 0), Ok(beyond));
        }
        assert_eq!(table.volume_write(other, b"x", None), Some(-27));
        assert_eq!(table.private_write(fd, b"d"), 1);
        assert_eq!(table.seek(fd, 0, 1), Ok(4));
        assert_eq!(table.volume_write(other, b"z", Some(0)), Some(1));
        assert_eq!(table.seek(other, 0, 1), Ok(beyond));
        assert_eq!(fs::metadata(&path).unwrap().len(), 4);
        assert_eq!(fs::read(path).unwrap(), b"zbcd");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn search_index_trie_maps_only_backed_pages_of_the_pinned_file() {
        use crate::platforms::memory::copy;
        use crate::subsystems::linux::memory::AddressSpace;
        const PAGE: u64 = crate::subsystems::linux::PAGE_SIZE as u64;
        const CAP: u64 = 128 * 1024;
        for (mapper, two_byte_id) in [
            ("document_dir/namespace_mapper", true),
            ("document_dir/corpus_mapper", false),
            ("schema_dir_temp/schema_type_mapper", true),
            ("schema_dir/schema_type_mapper", true),
        ] {
            let dir = format!("system_ce/0/appsearch/icing/{mapper}/key_mapper_dir");
            let (root, mut table, _) = search_volume_for(&dir);
            let mut space = AddressSpace::new();
            let open = |table: &mut Descriptors, suffix: &str| {
                let name = format!("/data/{dir}/key_mapper.{suffix}");
                let fd = table
                    .volume_open(name.as_bytes(), 0x42, 0o600)
                    .unwrap()
                    .unwrap();
                assert!(fd >= 3);
                fd as i32
            };
            let map = |space: &mut AddressSpace, table: &mut Descriptors, fd: i32, len| {
                space
                    .map([0, len, 3, 1, fd as u64, 0], |n| table.mapping_source(n))
                    .unwrap()
            };
            let header = open(&mut table, "h");
            assert!(table.recovery_mapping(header).is_none());
            table.grant_search_index().unwrap();
            assert!(table.recovery_mapping(header).is_none());
            assert_eq!(table.volume_truncate(header, PAGE as i64), Some(0));
            let h = map(&mut space, &mut table, header, PAGE);
            assert!(h > 0);
            assert_eq!(table.close(header), 0);
            assert!(space.accessible(h as usize, 1, true).unwrap());
            assert_eq!(space.munmap([h as u64, PAGE, 0, 0, 0, 0]), Ok(0));
            let bitmap = open(&mut table, "deleted");
            assert!(table.recovery_mapping(bitmap).is_none());
            assert_eq!(table.volume_truncate(bitmap, 4096), Some(0));
            let bits = map(&mut space, &mut table, bitmap, 4096);
            assert!(bits > 0);
            assert_eq!(space.msync_probe([bits as u64, 4096, 4, 0, 0, 0]), Ok(0));
            assert_eq!(space.munmap([bits as u64, 4096, 0, 0, 0, 0]), Ok(0));
            assert_eq!(table.volume_truncate(bitmap, 8192), Some(0));
            assert_eq!(table.recovery_mapping(bitmap).is_some(), two_byte_id);
            assert_eq!(table.volume_truncate(bitmap, 12288), Some(0));
            assert!(table.recovery_mapping(bitmap).is_none());
            assert_eq!(table.close(bitmap), 0);
            let other = open(&mut table, "nn");
            assert!(table.recovery_mapping(other).is_none());
            for suffix in ["n", "x", "s"] {
                let fd = open(&mut table, suffix);
                assert_eq!(map(&mut space, &mut table, fd, CAP - PAGE), -22);
                let a = map(&mut space, &mut table, fd, CAP);
                assert!(a > 0);
                let a = a as u64;
                assert_eq!(table.close(fd), 0);
                assert!(!space.accessible(a as usize, 1, false).unwrap());
                assert_eq!(space.mprotect([a, PAGE, 3, 0, 0, 0]), Ok(-13));
                let fd = open(&mut table, suffix);
                let key = table.resized_search_array(fd).unwrap();
                let len = if suffix == "s" { PAGE } else { 4 * PAGE };
                assert_eq!(table.volume_truncate(fd, 1), Some(-16));
                assert_eq!(table.volume_truncate(fd, len as i64), Some(0));
                space.materialize_array(key, len).unwrap();
                assert!(space.accessible(a as usize, len as usize, true).unwrap());
                assert!(!space.accessible((a + len) as usize, 1, true).unwrap());
                // SAFETY: the exclusive scratch view has one backed prefix.
                assert!(unsafe { copy::write(a as usize, b"abc") });
                assert_eq!(space.msync_probe([a, len, 4, 0, 0, 0]), Ok(0));
                assert_eq!(space.msync_probe([a, len + PAGE, 4, 0, 0, 0]), Ok(-22));
                let b = map(&mut space, &mut table, fd, CAP);
                assert!(b > 0);
                let mut value = [0; 3];
                assert!(copy::read(b as usize, &mut value));
                assert_eq!(&value, b"abc");
                assert_eq!(space.munmap([a + len, PAGE, 0, 0, 0, 0]), Ok(0));
                assert_eq!(table.volume_truncate(fd, CAP as i64), Some(0));
                space.materialize_array(key, CAP).unwrap();
                assert!(
                    space
                        .accessible((a + len + PAGE) as usize, 1, true)
                        .unwrap()
                );
                assert!(space.accessible(b as usize, CAP as usize, true).unwrap());
                assert_eq!(space.munmap([b as u64, CAP, 0, 0, 0, 0]), Ok(0));
                assert_eq!(space.munmap([a, len, 0, 0, 0, 0]), Ok(0));
                assert_eq!(table.volume_truncate(fd, 0), Some(-16));
                assert_eq!(
                    space.munmap([a + len + PAGE, CAP - len - PAGE, 0, 0, 0, 0]),
                    Ok(0)
                );
                assert_eq!(table.volume_truncate(fd, 0), Some(0));
                assert_eq!(table.close(fd), 0);
            }
            fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn search_index_schema_rename_preserves_inode_bound_views() {
        use crate::platforms::memory::copy;
        use crate::subsystems::linux::memory::AddressSpace;
        const DIR: &str =
            "system_ce/0/appsearch/icing/schema_dir_temp/schema_type_mapper/key_mapper_dir";
        const TEMP: &[u8] = b"/data/system_ce/0/appsearch/icing/schema_dir_temp";
        const FINAL: &[u8] = b"/data/system_ce/0/appsearch/icing/schema_dir";
        const FINAL_FILE: &[u8] = b"/data/system_ce/0/appsearch/icing/schema_dir/schema_type_mapper/key_mapper_dir/key_mapper.h";
        const PAGE: u64 = crate::subsystems::linux::PAGE_SIZE as u64;
        let (root, mut table, _) = search_volume_for(DIR);
        table.grant_search_index().unwrap();
        let fd = table
            .volume_open(format!("/data/{DIR}/key_mapper.h").as_bytes(), 0x42, 0o600)
            .unwrap()
            .unwrap() as i32;
        assert_eq!(table.volume_truncate(fd, PAGE as i64), Some(0));
        let mut space = AddressSpace::new();
        let view = space
            .map([0, PAGE, 3, 1, fd as u64, 0], |n| table.mapping_source(n))
            .unwrap();
        assert!(view > 0);
        // SAFETY: this scratch inode has a fully backed shared page.
        assert!(unsafe { copy::write(view as usize, b"schema") });
        assert_eq!(table.volume_rename(TEMP, FINAL, false), Ok(Some(0)));
        assert!(table.recovery_mapping(fd).is_none());
        let reopened = table.volume_open(FINAL_FILE, 2, 0).unwrap().unwrap() as i32;
        assert_eq!(table.volume_truncate(fd, 0), Some(-16));
        assert_eq!(table.volume_truncate(reopened, 0), Some(-16));
        let second = space
            .map([0, PAGE, 3, 1, reopened as u64, 0], |n| {
                table.mapping_source(n)
            })
            .unwrap();
        assert!(second > 0);
        let mut data = [0; 6];
        assert!(copy::read(second as usize, &mut data));
        assert_eq!(&data, b"schema");
        assert_eq!(space.msync_probe([view as u64, PAGE, 4, 0, 0, 0]), Ok(0));
        assert_eq!(space.munmap([view as u64, PAGE, 0, 0, 0, 0]), Ok(0));
        assert_eq!(space.munmap([second as u64, PAGE, 0, 0, 0, 0]), Ok(0));
        assert_eq!(table.volume_truncate(reopened, 0), Some(0));
        assert_eq!(table.close(reopened), 0);
        assert_eq!(table.close(fd), 0);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn search_index_lite_trie_keeps_mapping_and_growth_extents_distinct() {
        use crate::subsystems::linux::memory::AddressSpace;
        const DIR: &str = "system_ce/0/appsearch/icing/index_dir/idx";
        const PAGE: u64 = crate::subsystems::linux::PAGE_SIZE as u64;
        let (root, mut table, _) = search_volume_for(DIR);
        let mut space = AddressSpace::new();
        let open = |table: &mut Descriptors, name: &str| {
            let fd = table
                .volume_open(format!("/data/{DIR}/{name}").as_bytes(), 0x42, 0o600)
                .unwrap()
                .unwrap();
            assert!(fd >= 3);
            fd as i32
        };
        let map = |space: &mut AddressSpace, table: &mut Descriptors, fd: i32, len| {
            space
                .map([0, len, 3, 1, fd as u64, 0], |n| table.mapping_source(n))
                .unwrap()
        };
        let header = open(&mut table, "lite.lexicon.h");
        assert_eq!(table.volume_truncate(header, PAGE as i64), Some(0));
        assert!(table.recovery_mapping(header).is_none());
        table.grant_search_index().unwrap();
        let view = map(&mut space, &mut table, header, PAGE);
        assert!(view > 0);
        assert_eq!(space.munmap([view as u64, PAGE, 0, 0, 0, 0]), Ok(0));
        assert_eq!(table.close(header), 0);

        for name in [
            "main.lexicon.h",
            "lite.lexicon.prop.1",
            "lite.lexicon.prop.2.extra",
            "lite.lexicon.nn",
        ] {
            let fd = open(&mut table, name);
            assert_eq!(table.volume_truncate(fd, PAGE as i64), Some(0));
            assert!(table.recovery_mapping(fd).is_none());
            assert_eq!(table.close(fd), 0);
        }

        for name in [
            "lite.lexicon.deleted",
            "lite.lexicon.prop.0",
            "lite.lexicon.prop.2",
        ] {
            let bitmap = open(&mut table, name);
            const BITMAP_START: u64 = 4096;
            const BITMAP_LIMIT: u64 = 634880;
            assert!(table.recovery_mapping(bitmap).is_none());
            assert_eq!(table.volume_truncate(bitmap, BITMAP_START as i64), Some(0));
            let bits = map(&mut space, &mut table, bitmap, BITMAP_START);
            assert!(bits > 0);
            assert_eq!(
                space.msync_probe([bits as u64, BITMAP_START, 4, 0, 0, 0]),
                Ok(0)
            );
            assert_eq!(
                table.volume_truncate(bitmap, (BITMAP_LIMIT + BITMAP_START) as i64),
                Some(-16)
            );
            assert_eq!(table.volume_truncate(bitmap, 0), Some(-16));
            // IcingFlashBitmap grows the file while its previous mapping is
            // pinned, unmaps that view, then maps the new exact size.
            assert_eq!(table.volume_truncate(bitmap, BITMAP_LIMIT as i64), Some(0));
            assert_eq!(
                table.volume_truncate(bitmap, BITMAP_START as i64),
                Some(-16)
            );
            assert_eq!(space.munmap([bits as u64, BITMAP_START, 0, 0, 0, 0]), Ok(0));
            let grown = map(&mut space, &mut table, bitmap, BITMAP_LIMIT);
            assert!(grown > 0);
            assert_eq!(
                space.msync_probe([grown as u64, BITMAP_LIMIT, 4, 0, 0, 0]),
                Ok(0)
            );
            assert_eq!(
                space.munmap([grown as u64, BITMAP_LIMIT, 0, 0, 0, 0]),
                Ok(0)
            );
            assert_eq!(
                table.volume_truncate(bitmap, (BITMAP_LIMIT + BITMAP_START) as i64),
                Some(0)
            );
            assert!(table.recovery_mapping(bitmap).is_none());
            assert_eq!(table.close(bitmap), 0);
        }

        // The unaligned lengths come from the original r1 lite.lexicon
        // header observed on build 91, independently of the Rust formula.
        for (suffix, requested, mapped, max_file) in [
            ("n", 3_961_248, 3_964_928, 3_997_696),
            ("x", 3_961_248, 3_964_928, 3_997_696),
            ("s", 5_070_397, 5_079_040, 5_079_040),
        ] {
            let fd = open(&mut table, &format!("lite.lexicon.{suffix}"));
            assert_eq!(map(&mut space, &mut table, fd, requested - 1), -22);
            assert_eq!(map(&mut space, &mut table, fd, mapped), -22);
            let view = map(&mut space, &mut table, fd, requested);
            assert!(view > 0);
            let view = view as u64;
            assert!(!space.accessible(view as usize, 1, true).unwrap());
            let key = table.resized_search_array(fd).unwrap();
            assert_eq!(table.volume_truncate(fd, PAGE as i64), Some(0));
            space.materialize_array(key, PAGE).unwrap();
            assert!(
                space
                    .accessible(view as usize, PAGE as usize, true)
                    .unwrap()
            );
            assert!(!space.accessible((view + PAGE) as usize, 1, false).unwrap());
            assert_eq!(
                table.volume_truncate(fd, (max_file + PAGE) as i64),
                Some(-16)
            );
            assert_eq!(table.volume_truncate(fd, max_file as i64), Some(0));
            space.materialize_array(key, max_file).unwrap();
            assert!(
                space
                    .accessible(view as usize, mapped as usize, true)
                    .unwrap()
            );
            assert_eq!(space.msync_probe([view, mapped, 4, 0, 0, 0]), Ok(0));
            assert_eq!(
                space.msync_probe([view, mapped + PAGE, 4, 0, 0, 0]),
                Ok(-12)
            );
            assert_eq!(
                table.volume_truncate(fd, mapped as i64 - PAGE as i64),
                Some(-16)
            );

            let reopened = map(&mut space, &mut table, fd, requested);
            assert!(reopened > 0);
            assert!(
                space
                    .accessible(reopened as usize, mapped as usize, true)
                    .unwrap()
            );
            assert_eq!(space.munmap([view, mapped, 0, 0, 0, 0]), Ok(0));
            assert_eq!(space.munmap([reopened as u64, mapped, 0, 0, 0, 0]), Ok(0));
            assert_eq!(table.volume_truncate(fd, 0), Some(0));
            assert_eq!(table.close(fd), 0);
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn search_index_main_trie_discards_only_private_backed_pages() {
        use crate::platforms::memory::copy;
        use crate::subsystems::linux::memory::AddressSpace;
        const DIR: &str = "system_ce/0/appsearch/icing/index_dir/idx/main";
        const PAGE: u64 = crate::subsystems::linux::PAGE_SIZE as u64;
        let (root, mut table, _) = search_volume_for(DIR);
        let mut space = AddressSpace::new();
        let open = |table: &mut Descriptors, name: &str| {
            table
                .volume_open(format!("/data/{DIR}/{name}").as_bytes(), 0x42, 0o600)
                .unwrap()
                .unwrap() as i32
        };
        let map = |space: &mut AddressSpace,
                   table: &mut Descriptors,
                   fd: i32,
                   len,
                   flags,
                   prot,
                   offset| {
            space
                .map([0, len, prot, flags, fd as u64, offset], |n| {
                    table.mapping_source(n)
                })
                .unwrap()
        };
        let header = open(&mut table, "main-lexicon.h");
        assert_eq!(table.volume_truncate(header, PAGE as i64), Some(0));
        assert!(table.recovery_mapping(header).is_none());
        table.grant_search_index().unwrap();
        assert_eq!(map(&mut space, &mut table, header, PAGE, 2, 3, 0), -13);
        let view = map(&mut space, &mut table, header, PAGE, 1, 3, 0);
        assert!(view > 0);
        assert_eq!(space.munmap([view as u64, PAGE, 0, 0, 0, 0]), Ok(0));
        assert_eq!(table.close(header), 0);

        for name in [
            "main-lexicon.deleted.extra",
            "main-lexicon.prop.1",
            "main.lexicon.h",
            "main_index",
        ] {
            let fd = open(&mut table, name);
            assert_eq!(table.volume_truncate(fd, PAGE as i64), Some(0));
            assert!(table.recovery_mapping(fd).is_none());
            assert_eq!(table.close(fd), 0);
        }

        for (suffix, capacity) in [("n", 4_194_304), ("x", 4_194_304), ("s", 5_242_880)] {
            let name = format!("main-lexicon.{suffix}");
            let fd = open(&mut table, &name);
            assert_eq!(map(&mut space, &mut table, fd, capacity, 1, 3, 0), -13);
            assert_eq!(map(&mut space, &mut table, fd, capacity, 2, 7, 0), -13);
            assert_eq!(
                map(&mut space, &mut table, fd, capacity - PAGE, 2, 3, 0),
                -22
            );
            assert_eq!(map(&mut space, &mut table, fd, capacity, 2, 3, PAGE), -22);
            let view = map(&mut space, &mut table, fd, capacity, 2, 3, 0) as u64;
            assert!(view > 0 && view < i64::MAX as u64);
            assert!(!space.accessible(view as usize, 1, true).unwrap());
            assert_eq!(space.madvise([view, PAGE, 4, 0, 0, 0]), Ok(-22));
            let key = table.resized_search_array(fd).unwrap();
            let path = root.join(DIR).join(&name);
            assert_eq!(table.volume_truncate(fd, 2 * PAGE as i64), Some(0));
            space.materialize_array(key, 2 * PAGE).unwrap();
            assert!(
                space
                    .accessible(view as usize, (2 * PAGE) as usize, true)
                    .unwrap()
            );
            assert!(
                !space
                    .accessible((view + 2 * PAGE) as usize, 1, true)
                    .unwrap()
            );
            assert_eq!(table.volume_write(fd, b"old", Some(0)), Some(3));
            // SAFETY: the first two pages are materialized in the private
            // view. No other mapping or thread accesses its guest address.
            assert!(unsafe { copy::write(view as usize, b"new") });
            // SAFETY: the neighboring private page is also backed.
            assert!(unsafe { copy::write((view + PAGE) as usize, b"keep") });
            assert_eq!(&fs::read(&path).unwrap()[..3], b"old");
            assert_eq!(table.volume_write(fd, b"syn", Some(0)), Some(3));
            assert_eq!(table.volume_truncate(fd, PAGE as i64), Some(-16));
            assert_eq!(
                table.volume_truncate(fd, (capacity + PAGE) as i64),
                Some(-16)
            );
            assert!(
                space.views().unwrap().iter().any(|m| {
                    m.range.contains(&(view as usize)) && m.inode == key.1 && !m.shared
                })
            );
            assert_eq!(table.close(fd), 0);
            // Closing the guest descriptor leaves the private view pinned
            // to the same file. DONTNEED re-reads its first page only.
            assert_eq!(space.madvise([view, PAGE, 4, 0, 0, 0]), Ok(0));
            let mut bytes = [0; 4];
            assert!(copy::read(view as usize, &mut bytes[..3]));
            assert_eq!(&bytes[..3], b"syn");
            assert!(copy::read((view + PAGE) as usize, &mut bytes));
            assert_eq!(&bytes, b"keep");
            assert_eq!(
                &fs::read(&path).unwrap()[PAGE as usize..PAGE as usize + 4],
                &[0; 4]
            );
            let fd = open(&mut table, &name);
            assert_eq!(table.volume_truncate(fd, 0), Some(-16));
            assert_eq!(space.munmap([view + PAGE, PAGE, 0, 0, 0, 0]), Ok(0));
            assert_eq!(space.madvise([view, 2 * PAGE, 4, 0, 0, 0]), Ok(-12));
            assert_eq!(space.madvise([view, PAGE, 4, 0, 0, 0]), Ok(0));
            assert_eq!(table.volume_truncate(fd, capacity as i64), Some(0));
            space.materialize_array(key, capacity).unwrap();
            let last = view + capacity - PAGE;
            assert!(
                space
                    .accessible(last as usize, PAGE as usize, true)
                    .unwrap()
            );
            assert!(!space.accessible((view + PAGE) as usize, 1, true).unwrap());
            assert_eq!(space.mprotect([last, PAGE, 1, 0, 0, 0]), Ok(0));
            assert_eq!(space.madvise([last, PAGE, 4, 0, 0, 0]), Ok(0));
            assert!(
                space
                    .accessible(last as usize, PAGE as usize, false)
                    .unwrap()
            );
            assert!(
                !space
                    .accessible(last as usize, PAGE as usize, true)
                    .unwrap()
            );
            assert_eq!(space.munmap([view, PAGE, 0, 0, 0, 0]), Ok(0));
            assert_eq!(table.volume_truncate(fd, 0), Some(-16));
            assert_eq!(
                space.munmap([view + 2 * PAGE, capacity - 2 * PAGE, 0, 0, 0, 0]),
                Ok(0)
            );
            assert_eq!(table.volume_truncate(fd, 0), Some(0));
            assert_eq!(table.close(fd), 0);
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn search_index_main_deleted_bitmap_is_shared_and_bounded() {
        use crate::subsystems::linux::memory::AddressSpace;
        const DIR: &str = "system_ce/0/appsearch/icing/index_dir/idx/main";
        const PAGE: u64 = crate::subsystems::linux::PAGE_SIZE as u64;
        const START: u64 = 4096;
        const LIMIT: u64 = 135_168;
        let (root, mut table, _) = search_volume_for(DIR);
        let name = format!("/data/{DIR}/main-lexicon.deleted");
        let fd = table
            .volume_open(name.as_bytes(), 0x42, 0o600)
            .unwrap()
            .unwrap() as i32;
        assert_eq!(table.volume_truncate(fd, START as i64), Some(0));
        assert!(table.recovery_mapping(fd).is_none());
        table.grant_search_index().unwrap();
        let mut space = AddressSpace::new();
        let map = |space: &mut AddressSpace, table: &mut Descriptors, length, flags| {
            space
                .map([0, length, 3, flags, fd as u64, 0], |n| {
                    table.mapping_source(n)
                })
                .unwrap()
        };
        assert_eq!(map(&mut space, &mut table, START, 2), -13);
        assert_eq!(map(&mut space, &mut table, START + 1, 1), -22);
        let first = map(&mut space, &mut table, START, 1);
        assert!(first > 0);
        let first = first as u64;
        assert_eq!(space.msync_probe([first, START, 4, 0, 0, 0]), Ok(0));
        assert_eq!(table.volume_truncate(fd, (LIMIT + START) as i64), Some(-16));
        assert_eq!(table.volume_truncate(fd, LIMIT as i64), Some(0));
        assert_eq!(table.volume_truncate(fd, START as i64), Some(-16));
        assert_eq!(space.msync_probe([first, START + 1, 4, 0, 0, 0]), Ok(-22));
        assert_eq!(space.munmap([first, PAGE, 0, 0, 0, 0]), Ok(0));
        let grown = map(&mut space, &mut table, LIMIT, 1);
        assert!(grown > 0);
        let grown = grown as u64;
        assert_eq!(space.msync_probe([grown, LIMIT, 4, 0, 0, 0]), Ok(0));
        assert_eq!(table.volume_truncate(fd, 0), Some(-16));
        assert_eq!(space.munmap([grown, LIMIT, 0, 0, 0, 0]), Ok(0));
        assert_eq!(table.volume_truncate(fd, (LIMIT + START) as i64), Some(0));
        assert!(table.recovery_mapping(fd).is_none());
        assert_eq!(table.close(fd), 0);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn search_index_integer_header_waits_for_its_complete_metadata() {
        check_search_index_header("integer_index_dir", "integer_index.m", 24);
    }

    #[test]
    fn search_index_embedding_header_waits_for_its_complete_metadata() {
        check_search_index_header("embedding_index_dir", "metadata", 1024);
    }

    fn check_search_index_header(directory: &str, file: &str, size: u64) {
        use crate::platforms::memory::copy;
        use crate::subsystems::linux::memory::AddressSpace;
        let dir = format!("system_ce/0/appsearch/icing/{directory}");
        let (root, mut table, _) = search_volume_for(&dir);
        let name = format!("/data/{dir}/{file}");
        let half = vec![0; size as usize / 2];
        let open = |table: &mut Descriptors| {
            table
                .volume_open(name.as_bytes(), 0x42, 0o600)
                .unwrap()
                .unwrap() as i32
        };
        let mut space = AddressSpace::new();
        let map = |space: &mut AddressSpace,
                   table: &mut Descriptors,
                   fd: i32,
                   len,
                   flags,
                   prot,
                   offset| {
            space
                .map([0, len, prot, flags, fd as u64, offset], |n| {
                    table.mapping_source(n)
                })
                .unwrap()
        };
        let fd = open(&mut table);
        assert!(table.recovery_mapping(fd).is_none());
        table.grant_search_index().unwrap();
        let neighbor = format!("{name}.extra");
        let other = table
            .volume_open(neighbor.as_bytes(), 0x42, 0o600)
            .unwrap()
            .unwrap() as i32;
        assert!(table.recovery_mapping(other).is_none());
        assert_eq!(
            table.volume_write(other, &vec![0; size as usize], None),
            Some(size as i64)
        );
        assert!(table.written_search_header(other).is_none());
        assert_eq!(table.close(other), 0);
        assert_eq!(map(&mut space, &mut table, fd, size, 2, 3, 0), -13);
        assert_eq!(map(&mut space, &mut table, fd, size, 1, 7, 0), -13);
        assert_eq!(map(&mut space, &mut table, fd, size - 1, 1, 3, 0), -22);
        assert_eq!(map(&mut space, &mut table, fd, size, 1, 3, 16384), -22);
        let view = map(&mut space, &mut table, fd, size, 1, 3, 0);
        assert!(view > 0);
        let view = view as u64;
        assert_eq!(table.close(fd), 0);
        assert!(
            !space
                .accessible(view as usize, size as usize, false)
                .unwrap()
        );
        let writer = open(&mut table);
        assert_eq!(table.seek(writer, 0, 2), Ok(0));
        assert_eq!(table.private_write(writer, &half), half.len() as i64);
        assert!(table.written_search_header(writer).is_none());
        assert!(table.recovery_mapping(writer).is_none());
        assert!(!space.accessible(view as usize, 1, true).unwrap());
        assert_eq!(table.private_write(writer, &half), half.len() as i64);
        space
            .materialize_header(table.written_search_header(writer).unwrap())
            .unwrap();
        assert!(
            space
                .accessible(view as usize, size as usize, true)
                .unwrap()
        );
        // SAFETY: the complete header is now backed by the pinned scratch inode.
        assert!(unsafe { copy::write(view as usize, b"meta") });
        assert_eq!(space.msync_probe([view, size, 4, 0, 0, 0]), Ok(0));
        assert_eq!(table.volume_truncate(writer, 0), Some(-16));
        assert_eq!(table.volume_truncate(writer, (size + 1) as i64), Some(-16));
        assert_eq!(space.munmap([view, size, 0, 0, 0, 0]), Ok(0));
        assert_eq!(map(&mut space, &mut table, writer, size - 1, 1, 3, 0), -22);
        let reopened = map(&mut space, &mut table, writer, size, 1, 3, 0);
        assert!(reopened > 0);
        let mut data = [0; 4];
        assert!(copy::read(reopened as usize, &mut data));
        assert_eq!(&data, b"meta");
        assert_eq!(space.munmap([reopened as u64, size, 0, 0, 0, 0]), Ok(0));
        assert_eq!(table.volume_truncate(writer, (size + 1) as i64), Some(0));
        assert!(table.recovery_mapping(writer).is_none());
        assert_eq!(table.close(writer), 0);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn search_index_qualified_join_mapper_uses_its_own_vector_bounds() {
        use crate::platforms::memory::copy;
        use crate::subsystems::linux::memory::AddressSpace;
        const DIR: &str = "system_ce/0/appsearch/icing/qualified_id_join_index_dir/schema_joinable_id_to_posting_list_mapper";
        let (root, mut table, _) = search_volume_for(DIR);
        let mut space = AddressSpace::new();
        let open = |table: &mut Descriptors, suffix: &str| {
            let name = format!("/data/{DIR}/persistent_hash_map.{suffix}");
            table
                .volume_open(name.as_bytes(), 0x42, 0o600)
                .unwrap()
                .unwrap() as i32
        };
        let map = |space: &mut AddressSpace, table: &mut Descriptors, fd: i32, size, flags| {
            space
                .map([0, size, 3, flags, fd as u64, 0], |n| {
                    table.mapping_source(n)
                })
                .unwrap()
        };
        let metadata = open(&mut table, "m");
        assert!(table.recovery_mapping(metadata).is_none());
        table.grant_search_index().unwrap();
        let header = map(&mut space, &mut table, metadata, 32, 1);
        assert!(header > 0);
        let header = header as u64;
        assert!(!space.accessible(header as usize, 32, true).unwrap());
        assert_eq!(table.private_write(metadata, &[0; 32]), 32);
        space
            .materialize_header(table.written_search_header(metadata).unwrap())
            .unwrap();
        assert!(space.accessible(header as usize, 32, true).unwrap());
        // SAFETY: the scratch metadata has been materialized in its own inode.
        assert!(unsafe { copy::write(header as usize, b"join") });
        assert_eq!(space.msync_probe([header, 32, 4, 0, 0, 0]), Ok(0));
        assert_eq!(table.volume_truncate(metadata, 0), Some(-16));
        assert_eq!(space.munmap([header, 32, 0, 0, 0, 0]), Ok(0));
        assert_eq!(table.volume_truncate(metadata, 33), Some(0));
        assert!(table.recovery_mapping(metadata).is_none());
        assert_eq!(table.close(metadata), 0);

        let other = open(&mut table, "b.neighbor");
        assert_eq!(table.volume_truncate(other, 65536), Some(0));
        assert!(table.recovery_mapping(other).is_none());
        assert_eq!(table.close(other), 0);

        for (suffix, size, limit) in [
            ("b", 65536, 4_194_328),
            ("e", 24, 8_388_632),
            ("k", 24, 10_485_784),
        ] {
            let fd = open(&mut table, suffix);
            check_search_vector(&mut space, &mut table, fd, size, limit);
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn search_index_document_id_mapper_pins_its_own_vector() {
        check_document_vector("document_id_mapper", 131072, 33_685_504);
    }

    #[test]
    fn search_index_corpus_score_cache_pins_its_own_vector() {
        check_document_vector("corpus_score_cache", 131072, 262_144);
    }

    #[test]
    fn search_index_document_score_cache_pins_its_own_vector() {
        check_document_vector("score_cache", 327680, 84_213_760);
    }

    #[test]
    fn search_index_document_filter_cache_pins_its_own_vector() {
        check_document_vector("filter_cache", 196608, 50_528_256);
    }

    #[test]
    fn search_index_document_log_is_read_only_and_pins_materialized_extent() {
        use crate::platforms::memory::copy;
        use crate::subsystems::linux::memory::AddressSpace;
        const DIR: &str = "system_ce/0/appsearch/icing/document_dir";
        const PAGE: u64 = crate::subsystems::linux::PAGE_SIZE as u64;
        let (root, mut table, _) = search_volume_for(DIR);
        let name = format!("/data/{DIR}/document_log_v1");
        let writer = table
            .volume_open(name.as_bytes(), 0x42, 0o600)
            .unwrap()
            .unwrap() as i32;
        assert_eq!(table.private_write(writer, b"log!"), 4);
        assert_eq!(table.volume_truncate(writer, 1000), Some(0));
        let reader = table.volume_open(name.as_bytes(), 0, 0).unwrap().unwrap() as i32;
        assert!(table.recovery_mapping(reader).is_none());
        table.grant_search_index().unwrap();
        assert!(table.recovery_mapping(writer).is_none());
        let neighbor = table
            .volume_open(format!("{name}.extra").as_bytes(), 0x42, 0o600)
            .unwrap()
            .unwrap() as i32;
        assert_eq!(table.volume_truncate(neighbor, 1000), Some(0));
        assert_eq!(table.close(neighbor), 0);
        let neighbor = table
            .volume_open(format!("{name}.extra").as_bytes(), 0, 0)
            .unwrap()
            .unwrap() as i32;
        assert!(table.recovery_mapping(neighbor).is_none());
        assert_eq!(table.close(neighbor), 0);

        let mut space = AddressSpace::new();
        let map =
            |space: &mut AddressSpace, table: &Descriptors, fd: i32, len, prot, flags, offset| {
                space
                    .map([0, len, prot, flags, fd as u64, offset], |n| {
                        table.mapping_source(n)
                    })
                    .unwrap()
            };
        assert_eq!(map(&mut space, &table, reader, 1001, 1, 2, 0), -22);
        assert_eq!(map(&mut space, &table, reader, 1000, 3, 2, 0), -13);
        assert_eq!(map(&mut space, &table, reader, 1000, 5, 2, 0), -13);
        assert_eq!(map(&mut space, &table, reader, 1000, 1, 1, 0), -13);
        let view = map(&mut space, &table, reader, 1000, 1, 2, 0);
        assert!(view > 0);
        let view = view as u64;
        let mut data = [0; 4];
        assert!(copy::read(view as usize, &mut data));
        assert_eq!(&data, b"log!");
        assert!(!space.accessible(view as usize, 4, true).unwrap());
        assert_eq!(space.mprotect([view, PAGE, 3, 0, 0, 0]), Ok(-13));
        assert_eq!(space.mprotect([view, PAGE, 5, 0, 0, 0]), Ok(-13));
        assert_eq!(space.mmap([view, PAGE, 3, 0x32, u64::MAX, 0]), Ok(-13));
        assert_eq!(table.close(reader), 0);
        assert_eq!(table.volume_truncate(writer, 999), Some(-16));
        assert_eq!(
            table.volume_truncate(writer, (2 * PAGE + 1000) as i64),
            Some(0)
        );
        assert_eq!(space.munmap([view, 1000, 0, 0, 0, 0]), Ok(0));

        let reader = table.volume_open(name.as_bytes(), 0, 0).unwrap().unwrap() as i32;
        assert_eq!(
            map(&mut space, &table, reader, PAGE + 1001, 1, 2, PAGE),
            -22
        );
        let view = map(&mut space, &table, reader, PAGE + 1000, 1, 2, PAGE);
        assert!(view > 0);
        let view = view as u64;
        assert_eq!(table.close(reader), 0);
        assert_eq!(space.munmap([view, PAGE, 0, 0, 0, 0]), Ok(0));
        assert_eq!(table.volume_truncate(writer, (2 * PAGE) as i64), Some(-16));
        assert_eq!(space.munmap([view + PAGE, 1000, 0, 0, 0, 0]), Ok(0));
        assert_eq!(table.volume_truncate(writer, 255), Some(0));
        let reader = table.volume_open(name.as_bytes(), 0, 0).unwrap().unwrap() as i32;
        assert!(table.recovery_mapping(reader).is_none());
        assert_eq!(table.close(reader), 0);
        assert_eq!(table.close(writer), 0);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn search_index_usage_scores_pins_its_own_vector() {
        check_search_document_vector(
            "system_ce/0/appsearch/icing/document_dir/usage_store",
            "usage-scores",
            393216,
            101_056_512,
        );
    }

    fn check_document_vector(file: &str, size: u64, limit: i64) {
        check_search_document_vector(
            "system_ce/0/appsearch/icing/document_dir",
            file,
            size,
            limit,
        );
    }

    fn check_search_document_vector(dir: &str, file: &str, size: u64, limit: i64) {
        use crate::subsystems::linux::memory::AddressSpace;
        let (root, mut table, _) = search_volume_for(dir);
        let name = format!("/data/{dir}/{file}");
        let fd = table
            .volume_open(name.as_bytes(), 0x42, 0o600)
            .unwrap()
            .unwrap() as i32;
        assert_eq!(table.volume_truncate(fd, size as i64), Some(0));
        assert!(table.recovery_mapping(fd).is_none());
        table.grant_search_index().unwrap();
        let neighbor = format!("{name}.other");
        let other = table
            .volume_open(neighbor.as_bytes(), 0x42, 0o600)
            .unwrap()
            .unwrap() as i32;
        assert_eq!(table.volume_truncate(other, size as i64), Some(0));
        assert!(table.recovery_mapping(other).is_none());
        assert_eq!(table.close(other), 0);
        check_search_vector(&mut AddressSpace::new(), &mut table, fd, size, limit);
        fs::remove_dir_all(root).unwrap();
    }

    fn check_search_vector(
        space: &mut crate::subsystems::linux::memory::AddressSpace,
        table: &mut Descriptors,
        fd: i32,
        size: u64,
        limit: i64,
    ) {
        let map = |space: &mut crate::subsystems::linux::memory::AddressSpace,
                   table: &mut Descriptors,
                   fd: i32,
                   size,
                   flags| {
            space
                .map([0, size, 3, flags, fd as u64, 0], |n| {
                    table.mapping_source(n)
                })
                .unwrap()
        };
        assert_eq!(table.volume_truncate(fd, size as i64), Some(0));
        assert_eq!(map(space, table, fd, size, 2), -13);
        assert_eq!(map(space, table, fd, size + 1, 1), -22);
        let view = map(space, table, fd, size, 1);
        assert!(view > 0);
        let view = view as u64;
        assert_eq!(space.msync_probe([view, size, 4, 0, 0, 0]), Ok(0));
        assert_eq!(table.volume_truncate(fd, 0), Some(-16));
        assert_eq!(table.volume_truncate(fd, limit + 1), Some(-16));
        assert_eq!(table.volume_truncate(fd, limit), Some(0));
        assert!(space.msync_probe([view, size + 1, 4, 0, 0, 0]).unwrap() < 0);
        assert_eq!(space.munmap([view, size, 0, 0, 0, 0]), Ok(0));
        let reopened = map(space, table, fd, limit as u64, 1);
        assert!(reopened > 0);
        assert_eq!(
            space.munmap([reopened as u64, limit as u64, 0, 0, 0, 0]),
            Ok(0)
        );
        assert_eq!(table.volume_truncate(fd, limit + 1), Some(0));
        assert!(table.recovery_mapping(fd).is_none());
        assert_eq!(table.close(fd), 0);
    }

    #[test]
    fn search_index_hit_buffer_pins_header_and_offset_data() {
        use crate::platforms::memory::copy;
        use crate::subsystems::linux::memory::AddressSpace;
        const DIRECTORY: &str = "system_ce/0/appsearch/icing/index_dir/idx";
        const PAGE: u64 = crate::subsystems::linux::PAGE_SIZE as u64;
        const HEADER: u64 = 24;
        const DATA: u64 = 4_456_404;
        const MAPPED: u64 = DATA.next_multiple_of(PAGE);
        const FIRST_GROW: u64 = 147_456;
        const MAX_FILE: u64 = 4_571_136;
        let (root, mut table, _) = search_volume_for(DIRECTORY);
        let mut space = AddressSpace::new();
        let open = |table: &mut Descriptors, name: &str| {
            let path = format!("/data/{DIRECTORY}/{name}");
            let fd = table
                .volume_open(path.as_bytes(), 0x42, 0o600)
                .unwrap()
                .unwrap();
            assert!(fd >= 3);
            fd as i32
        };
        let map = |space: &mut AddressSpace, table: &mut Descriptors, fd: i32, length, offset| {
            space
                .map([0, length, 3, 1, fd as u64, offset], |n| {
                    table.mapping_source(n)
                })
                .unwrap()
        };
        let fd = open(&mut table, "lite.hb");
        assert!(table.recovery_mapping(fd).is_none());
        table.grant_search_index().unwrap();
        assert!(table.recovery_mapping(fd).is_none());
        assert_eq!(table.volume_truncate(fd, PAGE as i64), Some(0));
        let other = open(&mut table, "lite.hb.other");
        assert_eq!(table.volume_truncate(other, PAGE as i64), Some(0));
        assert!(table.recovery_mapping(other).is_none());
        assert_eq!(table.close(other), 0);

        for (length, offset) in [(HEADER + 1, 0), (DATA, 0), (HEADER, PAGE), (DATA, 2 * PAGE)] {
            assert_eq!(map(&mut space, &mut table, fd, length, offset), -22);
        }
        let header = map(&mut space, &mut table, fd, HEADER, 0);
        let data = map(&mut space, &mut table, fd, DATA, PAGE);
        assert!(header > 0 && data > 0);
        let (header, data) = (header as u64, data as u64);
        assert_eq!(table.close(fd), 0);
        assert!(
            space
                .accessible(header as usize, HEADER as usize, true)
                .unwrap()
        );
        assert!(!space.accessible(data as usize, 1, true).unwrap());
        // SAFETY: this scratch header is backed and exclusively held by the test.
        assert!(unsafe { copy::write(header as usize, b"head") });
        assert_eq!(space.msync_probe([header, HEADER, 4, 0, 0, 0]), Ok(0));
        assert_eq!(space.msync_probe([data, 1, 4, 0, 0, 0]), Ok(-22));

        let fd = open(&mut table, "lite.hb");
        let key = table.resized_search_array(fd).unwrap();
        assert_eq!(table.volume_truncate(fd, 0), Some(-16));
        assert_eq!(table.volume_truncate(fd, (PAGE + 1) as i64), Some(-16));
        assert_eq!(table.volume_truncate(fd, FIRST_GROW as i64), Some(0));
        space.materialize_array(key, FIRST_GROW).unwrap();
        let prefix = FIRST_GROW - PAGE;
        assert!(
            space
                .accessible(data as usize, prefix as usize, true)
                .unwrap()
        );
        assert!(!space.accessible((data + prefix) as usize, 1, true).unwrap());
        // SAFETY: the first growth has provided complete pages for this view.
        assert!(unsafe { copy::write(data as usize, b"hits") });
        assert_eq!(space.msync_probe([data, prefix, 4, 0, 0, 0]), Ok(0));
        assert_eq!(
            space.msync_probe([data, prefix + PAGE, 4, 0, 0, 0]),
            Ok(-22)
        );
        assert_eq!(
            table.volume_truncate(fd, (MAX_FILE + PAGE) as i64),
            Some(-16)
        );
        assert_eq!(table.volume_truncate(fd, MAX_FILE as i64), Some(0));
        space.materialize_array(key, MAX_FILE).unwrap();
        assert!(
            space
                .accessible(data as usize, MAPPED as usize, true)
                .unwrap()
        );
        assert_eq!(space.msync_probe([data, MAPPED, 4, 0, 0, 0]), Ok(0));
        assert_eq!(
            space.msync_probe([data, MAPPED + PAGE, 4, 0, 0, 0]),
            Ok(-12)
        );

        let reopened = map(&mut space, &mut table, fd, DATA, PAGE);
        assert!(reopened > 0);
        let mut value = [0; 4];
        assert!(copy::read(reopened as usize, &mut value));
        assert_eq!(&value, b"hits");
        assert!(copy::read(header as usize, &mut value));
        assert_eq!(&value, b"head");
        assert_eq!(space.munmap([data, MAPPED, 0, 0, 0, 0]), Ok(0));
        assert_eq!(space.munmap([reopened as u64, MAPPED, 0, 0, 0, 0]), Ok(0));
        assert_eq!(table.volume_truncate(fd, PAGE as i64), Some(-16));
        assert_eq!(space.munmap([header, HEADER, 0, 0, 0, 0]), Ok(0));
        assert_eq!(table.volume_truncate(fd, 0), Some(0));
        assert_eq!(table.close(fd), 0);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn search_index_grows_from_the_end_and_reopens_both_views() {
        use crate::platforms::memory::copy;
        use crate::subsystems::linux::memory::AddressSpace;
        let (root, mut table, _) = search_volume();
        table.grant_search_index().unwrap();
        let mut space = AddressSpace::new();
        let open = |table: &mut Descriptors, suffix: &str| {
            let name = format!("/data/{DIR}/persistent_hash_map.{suffix}");
            let fd = table
                .volume_open(name.as_bytes(), 0x42, 0o600)
                .unwrap()
                .unwrap();
            assert!(fd >= 3);
            fd as i32
        };
        let map = |table: &mut Descriptors, space: &mut AddressSpace, suffix, size| {
            let fd = open(table, suffix);
            let address = space
                .map([0, size, 3, 1, fd as u64, 0], |n| table.mapping_source(n))
                .unwrap();
            assert!(address > 0);
            assert_eq!(table.close(fd), 0);
            address as u64
        };
        // r1 Filesystem::OpenForAppend uses SEEK_END, not O_APPEND.
        let buckets = open(&mut table, "b");
        assert_eq!(table.private_write(buckets, &[1; 24]), 24);
        assert_eq!(table.close(buckets), 0);
        let writer = open(&mut table, "b");
        assert_eq!(table.seek(writer, 0, 2), Ok(24));
        assert_eq!(table.private_write(writer, &[0; 16384 - 24]), 16384 - 24);
        for _ in 1..4 {
            assert_eq!(table.private_write(writer, &[0; 16384]), 16384);
        }
        assert_eq!(table.close(writer), 0);
        let b = map(&mut table, &mut space, "b", 65536);
        // SAFETY: writable scratch bucket view, past the vector header.
        assert!(unsafe { copy::write(b as usize + 24, b"data") });
        assert_eq!(space.msync_probe([b, 65536, 4, 0, 0, 0]), Ok(0));
        let m = map(&mut table, &mut space, "m", 32);
        assert!(!space.accessible(m as usize, 32, false).unwrap());
        let writer = open(&mut table, "m");
        assert_eq!(table.seek(writer, 0, 2), Ok(0));
        assert_eq!(table.private_write(writer, &[0; 32]), 32);
        space
            .materialize_header(table.written_search_header(writer).unwrap())
            .unwrap();
        assert_eq!(table.close(writer), 0);
        assert!(space.accessible(m as usize, 32, true).unwrap());
        // SAFETY: the header now has backing, with no Rust aliases.
        assert!(unsafe { copy::write(m as usize, b"meta") });
        assert_eq!(space.msync_probe([m, 32, 4, 0, 0, 0]), Ok(0));
        assert_eq!(space.munmap([m, 32, 0, 0, 0, 0]), Ok(0));
        let writer = open(&mut table, "b");
        assert_eq!(table.volume_truncate(writer, 24), Some(-16));
        assert_eq!(space.munmap([b, 65536, 0, 0, 0, 0]), Ok(0));
        drop(table);

        let mut next = Descriptors::new();
        next.attach_test_volume(File::open(&root).unwrap(), u32::MAX);
        next.grant_search_index().unwrap();
        for (name, length, offset, expected) in [("m", 32, 0, b"meta"), ("b", 65536, 24, b"data")] {
            let address = map(&mut next, &mut space, name, length);
            let mut bytes = [0; 4];
            assert!(copy::read(address as usize + offset, &mut bytes));
            assert_eq!(&bytes, expected);
            assert_eq!(space.munmap([address, length, 0, 0, 0, 0]), Ok(0));
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn search_index_empty_header_waits_for_append_on_the_same_inode() {
        use crate::platforms::memory::copy;
        use crate::subsystems::linux::memory::AddressSpace;
        let (root, mut table, wal) = search_volume();
        table.grant_search_index().unwrap();
        let name = format!("/data/{DIR}/persistent_hash_map.m");
        let path = root.join(DIR).join("persistent_hash_map.m");
        let fd = table
            .volume_open(name.as_bytes(), 0x42, 0o600)
            .unwrap()
            .unwrap() as i32;
        let mut space = AddressSpace::new();
        let mut map = |len| space.map([0, len, 3, 1, fd as u64, 0], |n| table.mapping_source(n));
        assert_eq!(map(31), Ok(-22));
        let a = map(32).unwrap();
        let b = map(32).unwrap();
        assert!(a > 0 && b > 0);
        let (a, b) = (a as u64, b as u64);
        assert_eq!(table.close(fd), 0);
        assert_eq!(fs::metadata(&path).unwrap().len(), 0);
        assert_eq!(space.munmap([b, 32, 0, 0, 0, 0]), Ok(0));
        assert_eq!(space.mprotect([a, 32, 3, 0, 0, 0]), Ok(-13));
        assert_eq!(space.map([a, 16384, 3, 0x32, 0, 0], |_| None), Ok(-13));
        assert!(space.msync_probe([a, 32, 4, 0, 0, 0]).is_err());
        space
            .materialize_header(table.resource(wal).unwrap().observed_inode.unwrap())
            .unwrap();
        assert!(!space.accessible(a as usize, 32, false).unwrap());
        let out = table
            .volume_open(name.as_bytes(), 0x401, 0)
            .unwrap()
            .unwrap() as i32;
        assert_eq!(table.volume_write(out, &[1; 16], None), Some(16));
        assert!(table.written_search_header(out).is_none());
        assert!(!space.accessible(a as usize, 32, true).unwrap());
        assert_eq!(table.volume_write(out, &[2; 16], None), Some(16));
        space
            .materialize_header(table.written_search_header(out).unwrap())
            .unwrap();
        assert!(space.accessible(a as usize, 32, true).unwrap());
        let mut bytes = [0; 32];
        assert!(copy::read(a as usize, &mut bytes));
        assert_eq!(&bytes[..16], &[1; 16]);
        assert_eq!(&bytes[16..], &[2; 16]);
        assert_eq!(space.msync_probe([a, 32, 4, 0, 0, 0]), Ok(0));
        assert_eq!(table.volume_truncate(out, 0), Some(-16));
        assert_eq!(space.munmap([a, 32, 0, 0, 0, 0]), Ok(0));
        assert_eq!(table.volume_truncate(out, 0), Some(0));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn search_index_uses_its_own_grant_and_pins_only_materialized_ranges() {
        use crate::platforms::memory::copy;
        use crate::subsystems::linux::memory::AddressSpace;
        let (root, mut table, wal) = search_volume();
        let path = root.join(DIR);
        let name = format!("/data/{DIR}/persistent_hash_map.b");
        let fd = table
            .volume_open(name.as_bytes(), 0x42, 0o600)
            .unwrap()
            .unwrap() as i32;
        assert!(fd >= 3);
        assert_eq!(table.volume_truncate(fd, 65536), Some(0));
        assert!(table.mapping_source(fd).is_none());
        table.grant_search_index().unwrap();
        assert!(table.grant_search_index().is_err());
        let neighbor = format!("{name}.other");
        let other = table
            .volume_open(neighbor.as_bytes(), 0x42, 0o600)
            .unwrap()
            .unwrap() as i32;
        assert_eq!(table.volume_truncate(other, 65536), Some(0));
        assert!(table.mapping_source(other).is_none());
        let mut space = AddressSpace::new();
        let mut map = |len, prot, flags| {
            space.map([0, len, prot, flags, fd as u64, 0], |n| {
                table.mapping_source(n)
            })
        };
        assert_eq!(map(65537, 3, 1), Ok(-22));
        assert_eq!(map(65536, 7, 1), Ok(-13));
        assert_eq!(map(65536, 3, 2), Ok(-13));
        let addr = map(65536, 3, 1).unwrap();
        assert!(addr > 0);
        let a = addr as u64;
        assert!(table.mapping_source(wal).is_some());
        assert_eq!(table.close(fd), 0);
        let writer = table.volume_open(name.as_bytes(), 2, 0).unwrap().unwrap() as i32;
        // SAFETY: a still pinned writable scratch view without Rust aliases.
        assert!(unsafe { copy::write(a as usize, b"uri") });
        assert_eq!(space.msync_probe([a, 3, 4, 0, 0, 0]), Ok(0));
        assert_eq!(
            &fs::read(path.join("persistent_hash_map.b")).unwrap()[..3],
            b"uri"
        );
        assert_eq!(space.msync_probe([a, 65537, 4, 0, 0, 0]), Ok(-12));
        assert_eq!(space.munmap([a, 49152, 0, 0, 0, 0]), Ok(0));
        assert_eq!(space.msync_probe([a, 3, 4, 0, 0, 0]), Ok(-12));
        assert_eq!(table.volume_truncate(writer, 0), Some(-16));
        assert_eq!(space.munmap([a + 49152, 16384, 0, 0, 0, 0]), Ok(0));
        assert_eq!(table.volume_truncate(writer, 0), Some(0));
        assert!(table.mapping_source(writer).is_none());
        assert_eq!(table.volume_truncate(writer, 32), Some(0));
        let short = space
            .map([0, 32, 3, 1, writer as u64, 0], |n| table.mapping_source(n))
            .unwrap();
        assert!(short > 0);
        assert_eq!(space.msync_probe([short as u64, 33, 4, 0, 0, 0]), Ok(-22));
        assert_eq!(space.msync_probe([short as u64, 32, 4, 0, 0, 0]), Ok(0));
        assert_eq!(space.munmap([short as u64, 32, 0, 0, 0, 0]), Ok(0));
        drop(table);
        let mut next = Descriptors::new();
        next.attach_test_volume(File::open(&root).unwrap(), u32::MAX);
        next.grant_search_index().unwrap();
        let wal = next.volume_open(INDEX, 2, 0).unwrap().unwrap() as i32;
        assert!(wal >= 3 && next.mapping_source(wal).is_none());
        let mut artd = Descriptors::new();
        artd.attach_test_apk_reader(File::open(&root).unwrap());
        assert!(artd.grant_search_index().is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn recovery_index_close_releases_posix_locks_across_processes() {
        use crate::platforms::private_files::{LockKind, RecordLock};
        use crate::subsystems::linux::memory::AddressSpace;
        let lock = RecordLock {
            kind: LockKind::Exclusive,
            whence: 0,
            start: 120,
            length: 1,
            pid: 0,
        };
        const CHILD: &str = "AETHER_TEST_INDEX_LOCK_CHILD";
        if let Some(path) = std::env::var_os(CHILD) {
            let file = File::open(path).unwrap();
            let conflict = lock.conflict(&file).unwrap();
            assert_eq!(
                conflict.kind == LockKind::Exclusive,
                std::env::var("AETHER_TEST_LOCK_EXPECTED").unwrap() == "true"
            );
            return;
        }
        let (root, mut table, fd) = recovery_volume();
        let query = |expected: bool| {
            let result = crate::platforms::process::sealed(std::env::current_exe().unwrap())
                .arg("recovery_index_close_releases_posix_locks_across_processes")
                .env(CHILD, root.join("system/recoverablekeystore.db-shm"))
                .env("AETHER_TEST_LOCK_EXPECTED", expected.to_string())
                .output()
                .unwrap();
            assert!(
                result.status.success()
                    && String::from_utf8_lossy(&result.stdout).contains("1 passed"),
                "{result:?}"
            );
        };
        let mut space = AddressSpace::new();
        let alias = table.dup_record(fd, 9, true).unwrap() as i32;
        table.volume_lock(fd, lock, false).unwrap().unwrap();
        let addr = space
            .map([0, 32768, 3, 1, fd as u64, 0], |n| table.mapping_source(n))
            .unwrap();
        assert!(addr > 0);
        query(true);
        assert_eq!(table.close(alias), 0);
        query(false);
        table.volume_lock(fd, lock, false).unwrap().unwrap();
        assert_eq!(space.munmap([addr as u64, 32768, 0, 0, 0, 0]), Ok(0));
        query(true);
        assert_eq!(table.close(fd), 0);
        query(false);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn recovery_index_pins_the_last_fragment_and_preserves_shared_bytes() {
        use crate::platforms::memory::copy;
        use crate::subsystems::linux::memory::AddressSpace;
        let (root, mut table, fd) = recovery_volume();
        let mut space = AddressSpace::new();
        let other = table.volume_open(INDEX, 2, 0).unwrap().unwrap() as i32;
        let mut map = |n: i32, size, prot, flags, offset| {
            space.map([0, size, prot, flags, n as u64, offset], |n| {
                table.mapping_source(n)
            })
        };
        assert_eq!(map(fd, 32768, 5, 1, 0), Ok(-13));
        assert_eq!(map(fd, 32768, 3, 0x11, 0), Ok(-13));
        assert_eq!(map(fd, 32768, 3, 2, 0), Ok(-13));
        assert_eq!(map(fd, 32768, 3, 1, 16384), Ok(-22));
        assert_eq!(map(fd, 16384, 3, 1, 0), Ok(-22));
        assert_eq!(map(fd, 65536, 3, 1, 0), Ok(-22));
        let a = map(fd, 32768, 3, 1, 0).unwrap();
        let b = map(other, 32768, 3, 1, 0).unwrap();
        assert!(a > 0 && b > 0 && a != b);
        let (a, b) = (a as u64, b as u64);
        assert_eq!(space.mprotect([a, 32768, 5, 0, 0, 0]), Ok(-13));
        assert_eq!(space.map([a, 32768, 3, 0x32, 0, 0], |_| None), Ok(-13));
        assert!(space.mremap([a, 32768, 65536, 1, 0, 0]).is_err());
        // SAFETY: two live RW views of a private scratch inode, no Rust reference aliases them.
        assert!(unsafe { copy::write(a as usize + 16384, b"wal") });
        let mut bytes = [0; 3];
        assert!(copy::read(b as usize + 16384, &mut bytes));
        assert_eq!(&bytes, b"wal");
        assert_eq!(table.close(fd), 0);
        assert_eq!(space.munmap([b, 32768, 0, 0, 0, 0]), Ok(0));
        assert_eq!(space.munmap([a, 16384, 0, 0, 0, 0]), Ok(0));
        assert_eq!(table.volume_truncate(other, 0), Some(-16));
        assert_eq!(table.volume_open(INDEX, 0x202, 0), Ok(Some(-16)));
        assert_eq!(space.munmap([a + 16384, 16384, 0, 0, 0, 0]), Ok(0));
        assert_eq!(table.volume_truncate(other, 0), Some(0));
        assert!(table.mapping_source(other).is_none());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn recovery_index_excludes_other_generations_until_unmap() {
        use crate::subsystems::linux::memory::AddressSpace;
        let (root, table, fd) = recovery_volume();
        let mut space = AddressSpace::new();
        let a = space
            .map([0, 32768, 3, 1, fd as u64, 0], |n| table.mapping_source(n))
            .unwrap();
        assert!(a > 0);
        let mut second = Descriptors::new();
        second.attach_test_volume(File::open(&root).unwrap(), u32::MAX);
        assert!(second.grant_recovery_index().is_err());
        drop(table);
        assert!(second.grant_recovery_index().is_err());
        assert_eq!(space.munmap([a as u64, 32768, 0, 0, 0, 0]), Ok(0));
        second.grant_recovery_index().unwrap();
        assert!(second.grant_recovery_index().is_err());
        let mut artd = Descriptors::new();
        artd.attach_test_apk_reader(File::open(&root).unwrap());
        assert!(artd.grant_recovery_index().is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn recovery_index_rechecks_name_owner_mode_links_and_policy() {
        let (root, mut table, fd) = recovery_volume();
        let path = root.join("system/recoverablekeystore.db-shm");
        let other = root.join("system/alias");
        assert!(table.mapping_source(fd).is_some());
        let ro = table.volume_open(INDEX, 0, 0).unwrap().unwrap() as i32;
        assert!(table.mapping_source(ro).is_none());
        fs::hard_link(&path, &other).unwrap();
        assert!(table.mapping_source(fd).is_none());
        fs::remove_file(&other).unwrap();
        fs::rename(&path, &other).unwrap();
        std::os::unix::fs::symlink(&other, &path).unwrap();
        assert!(table.mapping_source(fd).is_none());
        fs::remove_file(&path).unwrap();
        fs::copy(&other, &path).unwrap();
        assert!(table.mapping_source(fd).is_none());
        fs::remove_file(&path).unwrap();
        fs::rename(&other, &path).unwrap();
        let file = File::open(&path).unwrap();
        let owner = crate::subsystems::android::inode::Identity::of(&file).unwrap();
        for gid in [10009, SYSTEM_UID] {
            crate::subsystems::android::inode::Identity {
                gid,
                mode: 0o660,
                ..owner.clone()
            }
            .record(&file)
            .unwrap();
            assert_eq!(table.mapping_source(fd).is_some(), gid == SYSTEM_UID);
        }
        for (uid, mode, label) in [
            (10009, 0o600, SYSTEM_DATA.label),
            (1000, 0o664, SYSTEM_DATA.label),
            (1000, 0o666, SYSTEM_DATA.label),
            (1000, 0o600, DEVICE.label),
        ] {
            crate::subsystems::android::inode::Identity {
                uid,
                mode,
                label: label.into(),
                ..owner.clone()
            }
            .record(&file)
            .unwrap();
            assert!(table.mapping_source(fd).is_none());
        }
        owner.record(&file).unwrap();
        drop(table);
        for bit in [6, 10] {
            let mut denied = Descriptors::new();
            denied.attach_test_volume(File::open(&root).unwrap(), u32::MAX ^ (1 << bit));
            denied.grant_recovery_index().unwrap();
            let fd = denied.volume_open(INDEX, 2, 0).unwrap().unwrap() as i32;
            assert!(fd >= 3 && denied.mapping_source(fd).is_none());
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn private_wal_index_needs_a_distinct_mapping_grant() {
        // AET-125 reproducer. Opening a volume file and even having file:map
        // in policy do not confer a shared-memory grant on the descriptor.
        use crate::subsystems::android::inode::Identity;
        use crate::subsystems::linux::memory::AddressSpace;
        let root = scratch();
        let system = root.join("system");
        fs::create_dir(&system).unwrap();
        for path in [&root, &system] {
            Identity {
                uid: SYSTEM_UID,
                gid: SYSTEM_UID,
                mode: 0o771,
                label: SYSTEM_DATA.label.into(),
            }
            .record(&File::open(path).unwrap())
            .unwrap();
        }
        let path = b"/data/system/recoverablekeystore.db-shm";
        let mut table = Descriptors::new();
        table.attach_test_volume(File::open(&root).unwrap(), u32::MAX);
        let fd = table.volume_open(path, 0x42, 0o600).unwrap().unwrap() as i32;
        assert!(fd >= 3);
        let alias = table.dup_record(fd, 9, true).unwrap() as i32;
        assert_eq!(table.volume_truncate(fd, 32768), Some(0));
        assert_eq!(table.close(fd), 0);
        let mut space = AddressSpace::new();
        let mut map = |files: &Descriptors, prot| {
            space.map([0, 32768, prot, 1, alias as u64, 0], |n| {
                files.mapping_source(n)
            })
        };
        assert_eq!(map(&table, 3), Ok(-9));
        assert_eq!(map(&table, 5), Ok(-9));
        let mut other = Descriptors::new();
        other.attach_test_apk_reader(File::open(&root).unwrap());
        assert_eq!(other.volume_open(path, 0, 0), Ok(None));
        assert_eq!(map(&other, 3), Ok(-9));
        assert_eq!(table.volume_truncate(alias, 0), Some(0));
        assert_eq!(map(&table, 3), Ok(-9));
        assert_eq!(table.close(alias), 0);
        assert_eq!(map(&table, 3), Ok(-9));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn system_sync_pins_both_directories_without_granting_volume_operations() {
        use super::super::{Content, O_CLOEXEC, O_PATH, volume::Backing};
        use crate::subsystems::android::inode::Identity;
        let root = scratch();
        let dir = |name: &str| File::open(root.join(name)).unwrap();
        for name in ["projection", "system"] {
            fs::DirBuilder::new()
                .mode(0o700)
                .create(root.join(name))
                .unwrap();
        }
        let identity = Identity {
            uid: SYSTEM_UID,
            gid: SYSTEM_UID,
            mode: 0o775,
            label: SYSTEM_DATA.label.into(),
        };
        identity.record(&dir(".")).unwrap();
        identity.record(&dir("system")).unwrap();
        let session = |rights, grant| {
            let mut table = Descriptors::new();
            table
                .publish(SYSTEM, dir("projection"), Some(SYSTEM_DATA.owner))
                .unwrap();
            if grant {
                table
                    .place_directory(
                        SYSTEM,
                        dir("projection"),
                        vec![],
                        Some(BTreeSet::new()),
                        SERVER_UMASK,
                        &SYSTEM_DATA,
                    )
                    .unwrap();
            }
            table.attach_test_volume(dir("."), rights);
            table
        };
        let mut plain = session(u32::MAX, false);
        let fd = plain.open(SYSTEM, 0).unwrap() as i32;
        assert!(plain.sync_private_file(fd).is_err());
        let mut refused = session(SEARCH, true);
        assert_eq!(refused.open(SYSTEM, 0), Ok(-13));
        let mut table = session(u32::MAX, true);
        let socket = b"/data/system/ndebugsocket";
        assert!(!plain.excludes_private_name(socket));
        assert!(table.excludes_private_name(socket));
        assert!(!table.excludes_private_name(b"/data/system/../ndebugsocket"));
        assert!(!table.excludes_private_name(b"/data/system2/ndebugsocket"));
        assert!(!root.join("projection/ndebugsocket").exists());
        let fd = table.open(SYSTEM, O_CLOEXEC).unwrap() as i32;
        assert!(fd >= 3 && table.opened[&fd].cloexec);
        let Content::File(resource) = &table.opened[&fd].content else {
            panic!()
        };
        let Some(Backing::SystemDirectory(pinned)) = &resource.volume else {
            panic!()
        };
        assert_eq!(
            pinned.metadata().unwrap().ino(),
            dir("system").metadata().unwrap().ino()
        );
        assert_eq!(
            resource.file.metadata().unwrap().ino(),
            dir("projection").metadata().unwrap().ino()
        );
        let weak = Arc::downgrade(pinned);
        assert!(!resource.in_volume());
        assert!(table.transferable_file(fd).is_none());
        assert_eq!(table.volume_write(fd, b"x", None), None);
        assert_eq!(table.volume_set_open_mode(fd, 0o777), None);
        fs::rename(root.join("system"), root.join("moved")).unwrap();
        assert_eq!(table.sync_private_file(fd), Ok(0));
        assert_eq!(table.open(SYSTEM, 0), Ok(-2));
        assert_eq!(table.close(fd), 0);
        assert!(weak.upgrade().is_none());
        assert_eq!(table.sync_private_file(fd), Ok(-9));
        assert_eq!(table.open(SYSTEM, O_PATH), Ok(fd.into()));
        assert_eq!(table.sync_private_file(fd), Ok(-9));
        fs::rename(root.join("moved"), root.join("system")).unwrap();
        Identity {
            uid: 2000,
            ..identity
        }
        .record(&dir("system"))
        .unwrap();
        assert_eq!(table.open(SYSTEM, 0), Ok(-13));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn module_state_is_refused_outside_its_paths_and_without_a_session() {
        let root = scratch();
        let mut table = Descriptors::new();
        for (path, expected) in [
            (SERVER_STATE[0].0, io::ErrorKind::PermissionDenied),
            (
                b"/data/misc/apexdata/com.android.wifi",
                io::ErrorKind::InvalidInput,
            ),
            (
                b"/data/misc/apexdata/com.android.permission/..",
                io::ErrorKind::InvalidInput,
            ),
            (b"/data/misc/apexdata", io::ErrorKind::InvalidInput),
        ] {
            let error = table
                .grant_server_state(path, File::open(&root).unwrap())
                .unwrap_err();
            assert_eq!(error.kind(), expected);
        }
        assert!(table.exports.is_empty() && table.private_directories.is_empty());
        fs::remove_dir(root).unwrap();
    }

    #[test]
    fn module_state_keeps_the_reference_identity_and_private_files() {
        let root = scratch();
        let mut table = Descriptors::new();
        let path = SERVER_STATE[0].0;
        table
            .place_directory(
                path,
                File::open(&root).unwrap(),
                Vec::new(),
                None,
                SERVER_UMASK,
                &MODULE_STATE,
            )
            .unwrap();
        let directory = table.by_path(path).unwrap();
        assert_eq!(directory.owner, Some((0, 1000)));
        assert_eq!(directory.private_mode, Some(0o40771));

        // An AtomicFile write: create with 0666, then rename over the base name.
        let pending = [path, b"/access.abx.new"].concat();
        let base = [path, b"/access.abx"].concat();
        let fd = table.private_open(&pending, 0x241, 0o666).unwrap().unwrap();
        assert_eq!(table.private_write(fd as i32, b"state"), 5);
        assert_eq!(table.close(fd as i32), 0);
        assert_eq!(table.private_rename(&pending, &base, true), Ok(0));
        let file = table.by_path(&base).unwrap();
        assert_eq!(file.owner, Some((1000, 1000)));
        assert_eq!(file.private_mode, Some(0o100600));
        assert_eq!(fs::read(root.join("access.abx")).unwrap(), b"state");

        // The reserve copy stays inside the directory; nothing leaves through it.
        let source = table.private_open(&base, 0, 0).unwrap().unwrap() as i32;
        let reserve = [path, b"/access.abx.reservecopy"].concat();
        let copy = table.private_open(&reserve, 0x241, 0o666).unwrap().unwrap() as i32;
        assert_eq!(table.sendfile(copy, source, None, 64), Ok(5));
        assert_eq!(table.sendfile(copy, source, None, 64), Ok(0));
        assert_eq!(
            fs::read(root.join("access.abx.reservecopy")).unwrap(),
            b"state"
        );
        fs::create_dir(root.join("other")).unwrap();
        fs::set_permissions(root.join("other"), fs::Permissions::from_mode(0o700)).unwrap();
        table
            .place_directory(
                SERVER_STATE[1].0,
                File::open(root.join("other")).unwrap(),
                Vec::new(),
                None,
                SERVER_UMASK,
                &MODULE_STATE,
            )
            .unwrap();
        let other = [SERVER_STATE[1].0, b"/access.abx"].concat();
        let other = table.private_open(&other, 0x241, 0o666).unwrap().unwrap() as i32;
        assert!(table.sendfile(other, source, None, 64).is_err());

        // The grant reaches immediate children only.
        for outside in [
            [path, b"/nested/file"].concat(),
            [path, b"/../com.android.wifi/file"].concat(),
        ] {
            let reply = table.private_open(&outside, 0x241, 0o600);
            assert!(reply.is_none_or(|r| r == Ok(-13)), "{reply:?}");
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn package_settings_survive_an_interrupted_rewrite() {
        // The fork of another test would keep the store locked for a moment.
        crate::shared::testing::isolated(
            module_path!(),
            "package_settings_survive_an_interrupted_rewrite",
            rewrite_package_settings,
        );
    }

    fn rewrite_package_settings() {
        use crate::subsystems::linux::verity::IntegrityEnvironment;
        let root = scratch();
        for name in ["anchor", "objects", "first", "second", "third"] {
            fs::DirBuilder::new()
                .mode(0o700)
                .create(root.join(name))
                .unwrap();
        }
        let dir = |name: &str| File::open(root.join(name)).unwrap();
        let authority = IntegrityEnvironment::create(dir("anchor"), dir("objects")).unwrap();
        let id = authority.identity();
        let names = super::super::protected::record_names(SYSTEM);
        let session = |directory: &str, authority: IntegrityEnvironment| {
            let restored =
                super::super::protected::restore(&authority, SYSTEM, &dir(directory), &names)
                    .unwrap();
            let mut table = Descriptors::new();
            let mut restored = restored;
            let children = std::mem::take(&mut restored.children);
            table
                .place_directory(
                    SYSTEM,
                    dir(directory),
                    children,
                    Some(names.clone()),
                    SERVER_UMASK,
                    &SYSTEM_DATA,
                )
                .unwrap();
            table.seal_restored(restored);
            table.integrity = Some(authority);
            table
        };
        const MAIN: &[u8] = b"/data/system/packages.xml";
        const BACKUP: &[u8] = b"/data/system/packages-backup.xml";
        const RESERVE: &[u8] = b"/data/system/packages.xml.reservecopy";
        // The steps of ResilientAtomicFile up to the sealing of both copies.
        let write = |table: &mut Descriptors, bytes: &[u8]| {
            if table.by_path(MAIN).is_some() {
                assert_eq!(table.private_rename(MAIN, BACKUP, true), Ok(0));
            }
            assert!(matches!(table.private_remove(RESERVE), Ok(0 | -2)));
            let mut open =
                |path, flags| table.private_open(path, flags, 0o666).unwrap().unwrap() as i32;
            let (out, input) = (open(MAIN, 0x241), open(MAIN, 0));
            let (copy, copied) = (open(RESERVE, 0x241), open(RESERVE, 0));
            assert_eq!(table.private_write(out, bytes), bytes.len() as i64);
            for refused in [0o640, 0o666, 0o771] {
                assert_eq!(table.chmod_private(out, refused), -1);
            }
            assert_eq!(table.chmod_private(out, 0o660), 0);
            assert!(table.chown_private(out, 1000, 1032).is_err());
            assert_eq!(table.close(out), 0);
            assert!(matches!(table.private_remove(BACKUP), Ok(0 | -2)));
            assert_eq!(table.sendfile(copy, input, None, 4096), Ok(bytes.len() as i64));
            assert_eq!(table.chmod_private(copy, 0o660), 0);
            assert_eq!(table.close(copy), 0);
            (input, copied)
        };
        let mut table = session("first", authority);
        for name in [
            "packages.xml.bak",
            "packages.list",
            "authentication_stats",
            "users",
        ] {
            let path = [SYSTEM, b"/", name.as_bytes()].concat();
            assert!(table.private_open(&path, 0x241, 0o666).is_none());
            assert!(table.private_remove(&path).is_err());
        }
        for fd in <[i32; 2]>::from(write(&mut table, b"first")) {
            assert_eq!(table.enable_verity(fd), 0);
        }
        let file = table.by_path(MAIN).unwrap();
        assert_eq!(file.private_mode, Some(0o100660));
        assert!(file.is_sealed());
        // The backup is gone from the guest, and the new contents never sealed.
        write(&mut table, b"second");
        assert!(table.by_path(BACKUP).is_none());
        drop(table);

        let open = || IntegrityEnvironment::open(dir("anchor"), dir("objects"), id).unwrap();
        let mut table = session("second", open());
        assert!(table.by_path(MAIN).is_none() && table.by_path(RESERVE).is_none());
        assert_eq!(
            fs::read(root.join("second/packages-backup.xml")).unwrap(),
            b"first"
        );
        // A sealed record cannot leave the names the next session restores.
        assert!(
            table
                .private_rename(BACKUP, b"/data/system/other", true)
                .is_err()
        );
        assert_eq!(table.private_open(BACKUP, 2, 0), Some(Ok(-1)));
        assert_eq!(table.private_rename(BACKUP, MAIN, true), Ok(0));
        for fd in <[i32; 2]>::from(write(&mut table, b"third")) {
            assert_eq!(table.enable_verity(fd), 0);
        }
        drop(table);

        let table = session("third", open());
        for name in [MAIN, RESERVE] {
            assert!(table.by_path(name).unwrap().is_sealed());
        }
        assert!(table.by_path(BACKUP).is_none());
        assert_eq!(fs::read(root.join("third/packages.xml")).unwrap(), b"third");
        drop(table);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn package_list_takes_only_its_reference_mode_and_group() {
        let root = scratch();
        let mut table = Descriptors::new();
        let names = [
            "packages.list",
            "packages.list.tmp",
            "display-manager-state.xml",
            "display-manager-state.xml.new",
        ]
        .map(|name| name.as_bytes().to_vec());
        table
            .place_directory(
                SYSTEM,
                File::open(&root).unwrap(),
                Vec::new(),
                Some(names.into()),
                SERVER_UMASK,
                &SYSTEM_DATA,
            )
            .unwrap();
        let mut create =
            |path: &[u8]| table.private_open(path, 0x241, 0o666).unwrap().unwrap() as i32;
        use crate::subsystems::linux::creation_label;
        let other = create(b"/data/system/display-manager-state.xml");
        // Settings labels the list, and nothing else, through attr/fscreate.
        let staging = b"/data/system/packages.list.tmp";
        assert!(table.private_open(staging, 0x241, 0o666).unwrap().is_err());
        creation_label::set(Some("u:object_r:system_data_file:s0".into()));
        assert!(table.private_open(staging, 0x241, 0o666).unwrap().is_err());
        creation_label::set(Some("u:object_r:packages_list_file:s0".into()));
        let state = b"/data/system/display-manager-state.xml.new";
        assert!(table.private_open(state, 0x241, 0o666).unwrap().is_err());
        let fd = table.private_open(staging, 0x241, 0o666).unwrap().unwrap() as i32;
        creation_label::set(None);
        assert_eq!(table.chmod_private(fd, 0o644), -1);
        assert_eq!(table.chmod_private(fd, 0o640), 0);
        assert_eq!(table.chmod_private(other, 0o640), -1);
        for (uid, gid) in [(0, 1032), (1000, 0), (10000, 1032), (1000, 1013)] {
            assert_eq!(table.chown_private(fd, uid, gid), Ok(-1));
        }
        assert_eq!(table.chown_private(99, 1000, 1032), Ok(-9));
        assert!(table.chown_private(other, 1000, 1032).is_err());
        assert_eq!(table.chown_private(fd, 1000, 1032), Ok(0));
        assert_eq!(table.close(fd), 0);
        let list = b"/data/system/packages.list";
        assert_eq!(
            table.private_rename(b"/data/system/packages.list.tmp", list, true),
            Ok(0)
        );
        // The identity belongs to the file, whoever opens it next.
        let fd = table.private_open(list, 0, 0).unwrap().unwrap() as i32;
        for file in [table.by_path(list).unwrap(), table.resource(fd).unwrap()] {
            assert_eq!(file.owner, Some((1000, 1032)));
            assert_eq!(file.private_mode, Some(0o100640));
        }
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod recovery_tests {
    use super::*;
    use crate::subsystems::linux::verity::IntegrityEnvironment;
    use std::{
        fs,
        os::unix::{fs::DirBuilderExt, process::ExitStatusExt},
        path::Path,
    };

    const USERS: &[u8] = b"/data/system/users";
    const PRIMARY: &[u8] = b"/data/system/users/0.xml";
    const BACKUP: &[u8] = b"/data/system/users/0.xml.backup";
    const CHILD_DIR: &str = "AETHER_TEST_VERITY_RECOVERY_DIR";

    fn reopen(root: &Path) -> IntegrityEnvironment {
        let id = fs::read(root.join("id")).unwrap().try_into().unwrap();
        IntegrityEnvironment::open(
            File::open(root.join("anchor")).unwrap(),
            File::open(root.join("objects")).unwrap(),
            id,
        )
        .unwrap()
    }

    fn interrupt_writer(root: &Path, finish: bool) {
        let mut table = Descriptors::new();
        let directory = File::open(root.join("work")).unwrap();
        table.integrity = Some(reopen(root));
        let stat = directory.metadata().unwrap();
        table.exports.insert(
            USERS.to_vec(),
            FileResource {
                file: Arc::new(directory),
                owner: Some((1000, 1000)),
                system_mode: None,
                private_mode: Some(0o40775),
                sealed: None,
                transferable: false,
                volume: None,
                observed_inode: Some((stat.dev(), stat.ino())),
            },
        );
        table.private_directories.insert(
            USERS.to_vec(),
            PrivateDirectory {
                entries: BTreeSet::new(),
                umask: SERVER_UMASK,
                allowed: Some([b"0.xml".to_vec(), b"0.xml.backup".to_vec()].into()),
            },
        );
        let stage = |table: &mut Descriptors, bytes: &[u8]| {
            let fd = table.private_open(PRIMARY, 0x41, 0o600).unwrap().unwrap() as i32;
            assert!(fd >= 3);
            assert_eq!(table.private_write(fd, bytes), bytes.len() as i64);
            assert_eq!(table.chmod_private(fd, 0o771), 0);
            assert_eq!(table.sync_private_file(fd), Ok(0));
            assert_eq!(table.close(fd), 0);
            table.private_open(PRIMARY, 0, 0).unwrap().unwrap() as i32
        };
        let reader = stage(&mut table, b"old");
        assert_eq!(table.enable_verity(reader), 0);
        assert_eq!(table.private_rename(PRIMARY, BACKUP, false), Ok(0));
        let new_reader = stage(&mut table, b"new");
        assert_eq!(table.private_remove(BACKUP), Ok(0));
        assert_eq!(table.private_open(BACKUP, 0, 0), Some(Ok(-2)));
        if finish {
            assert_eq!(table.enable_verity(new_reader), 0);
            assert_eq!(
                table.read(reader, &mut [0; 3], Some(0), |data| data == b"old"),
                Ok(3)
            );
        }
        // SAFETY: raise takes only a signal number. Terminate this fixture child
        // while every descriptor and the exclusive authority lock are still live.
        unsafe { libc::raise(libc::SIGKILL) };
        panic!("SIGKILL returned");
    }

    #[test]
    fn interruption_between_backup_removal_and_seal_recovers_one_generation() {
        if let Some(dir) = std::env::var_os(CHILD_DIR) {
            interrupt_writer(
                Path::new(&dir),
                std::env::var_os("AETHER_TEST_VERITY_FINISH").is_some(),
            );
            return;
        }
        for finish in [false, true] {
            let mut random = [0; 8];
            crate::platforms::process::entropy(&mut random).unwrap();
            let root = std::env::temp_dir()
                .join(format!("aether-verity-{:016x}", u64::from_ne_bytes(random)));
            for path in [
                &root,
                &root.join("anchor"),
                &root.join("objects"),
                &root.join("work"),
            ] {
                fs::DirBuilder::new().mode(0o700).create(path).unwrap();
            }
            let env = IntegrityEnvironment::create(
                File::open(root.join("anchor")).unwrap(),
                File::open(root.join("objects")).unwrap(),
            )
            .unwrap();
            fs::write(root.join("id"), env.identity()).unwrap();
            drop(env);
            let mut child = crate::platforms::process::sealed(std::env::current_exe().unwrap());
            let name = "subsystems::linux::descriptors::private_directory::recovery_tests::interruption_between_backup_removal_and_seal_recovers_one_generation";
            child
                .args(["--exact", name])
                .env(CHILD_DIR, &root)
                .env_remove("AETHER_TEST_VERITY_FINISH");
            if finish {
                child.env("AETHER_TEST_VERITY_FINISH", "1");
            }
            let status = child.output().unwrap();
            assert_eq!(
                status.status.signal(),
                Some(libc::SIGKILL),
                "{}",
                String::from_utf8_lossy(&status.stdout)
            );
            let env = reopen(&root);
            let (name, expected, absent) = if finish {
                (PRIMARY, b"new", BACKUP)
            } else {
                (BACKUP, b"old", PRIMARY)
            };
            assert_eq!(env.read(name).unwrap(), expected);
            assert_eq!(
                env.read(absent).unwrap_err().kind(),
                io::ErrorKind::NotFound
            );
            drop(env);
            fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn fsync_allows_owned_app_cache_directory_only() {
        use super::super::{Content, Descriptor, FileResource};
        let root = std::env::temp_dir().join(format!("aet-cache-fsync-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let dir = Arc::new(File::open(&root).unwrap());
        let res = |owner: (u32, u32), mode: Option<u32>| FileResource {
            file: Arc::clone(&dir),
            owner: Some(owner),
            observed_inode: None,
            system_mode: mode,
            private_mode: None,
            sealed: None,
            transferable: false,
            volume: None,
        };
        assert!(owned_cache_dir(10009, &res((10009, 20009), Some(0o42771))));
        assert!(!owned_cache_dir(10009, &res((10010, 20010), Some(0o42771))));
        assert!(!owned_cache_dir(10009, &res((10009, 20009), None)));
        assert!(!owned_cache_dir(1000, &res((1000, 11000), Some(0o42771))));
        // End-to-end refusal when guest_uid is the default non-app UID (2000).
        let mut table = Descriptors::new();
        table.opened.insert(
            17,
            Descriptor {
                content: Content::File(res((2000, 12000), Some(0o42771))),
                name: b"/data/user/0/example.app/cache".to_vec(),
                offset: 0,
                cloexec: true,
                status_flags: 0x20000,
            },
        );
        assert!(table.sync_private_file(17).is_err());
        drop((table, dir));
        fs::remove_dir_all(&root).unwrap();
    }
}

fn owned_cache_dir(uid: u32, resource: &super::FileResource) -> bool {
    uid >= 10000
        && resource.owner == Some((uid, uid + 10000))
        && resource.system_mode == Some(0o42771)
}
