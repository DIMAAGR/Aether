//! Mediated projection of private system data from session-owned handles.
//! Android access vectors come from the pinned enforcing policy of the caller.
use super::{Descriptors, FileResource};
use std::{collections::BTreeSet, fs::File, io, os::unix::fs::MetadataExt, sync::Arc};

const SYSTEM_UID: u32 = 1000;
const DIRECTORY_CLASS: u16 = 8;
const FILE_CLASS: u16 = 6;
// Bit positions are the reference selinuxfs permission numbers minus one.
const READ_OPEN_GETATTR: u32 = (1 << 1) | (1 << 18) | (1 << 4);
const SEARCH: u32 = 1 << 28;
const WATCH: u32 = 1 << 20;
const WRITE: u32 = 1 << 2;
const CHANGE_NAMES: u32 = (1 << 25) | (1 << 26);
const CHANGE_FILE: u32 = (1 << 3) | (1 << 5) | (1 << 11) | (1 << 13); // create, setattr, unlink, rename

pub(super) struct PrivateDirectory {
    pub(super) entries: BTreeSet<Vec<u8>>,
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

    pub(super) fn enumerated(&self) -> bool {
        self.allowed.is_none()
    }
}

impl Descriptors {
    pub(in crate::subsystems::linux) fn publish_system_directory(
        &mut self,
        path: &[u8],
        directory: File,
        children: Vec<(Vec<u8>, File)>,
    ) -> io::Result<()> {
        self.publish_directory(path, directory, children, None)
    }

    pub(in crate::subsystems::linux) fn grant_display_state(&mut self) -> io::Result<()> {
        let root = b"/data/system".as_slice();
        let directory = self.exports.get(root).ok_or(io::ErrorKind::NotFound)?;
        if !self.binder_domain().is_some_and(|d| d.is_system_server())
            || directory.owner != Some((SYSTEM_UID, SYSTEM_UID))
            || directory.private_mode.is_some()
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let handle = directory.file.try_clone()?;
        let names = [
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
        self.publish_directory(root, handle, existing, Some(names))
    }

    pub(super) fn publish_directory(
        &mut self,
        path: &[u8],
        directory: File,
        children: Vec<(Vec<u8>, File)>,
        allowed: Option<BTreeSet<Vec<u8>>>,
    ) -> io::Result<()> {
        let denied = || io::Error::from(io::ErrorKind::PermissionDenied);
        let domain = self.binder_domain().ok_or_else(denied)?;
        if !crate::platforms::process::is_initial_thread()
            || !domain.is_system_server()
            || domain.uid() != SYSTEM_UID
        {
            return Err(denied());
        }
        for (class, required) in [
            (
                DIRECTORY_CLASS,
                READ_OPEN_GETATTR | SEARCH | WATCH | WRITE | CHANGE_NAMES,
            ),
            (FILE_CLASS, READ_OPEN_GETATTR | WRITE | WATCH | CHANGE_FILE),
        ] {
            domain.require_initial_access("u:object_r:system_data_file:s0", class, required)?;
        }
        if (allowed.is_none() && (!path.starts_with(b"/data/system/") || self.has_path(path)))
            || !super::exports::absolute(path)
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
            entries.push((path.to_vec(), directory, 0o40700, (stat.dev(), stat.ino())));
        }

        let make_entry = |file: File, mode, key| FileResource {
            file: Arc::new(file),
            owner: Some((SYSTEM_UID, SYSTEM_UID)),
            system_mode: None,
            private_mode: Some(mode),
            sealed: None,
            transferable: false,
            observed_inode: Some(key),
        };
        for (name, file, mode, key) in entries {
            self.exports.insert(name, make_entry(file, mode, key));
        }
        self.private_directories.insert(
            path.to_vec(),
            PrivateDirectory {
                entries: names,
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
        self.private_directories
            .get(path)
            .is_some_and(|d| d.enumerated())
    }

    fn private_child<'a>(&self, path: &'a [u8]) -> Option<(&'a [u8], &'a [u8])> {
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
        self.private_child(path)?;
        Some(self.open_private_file(path, flags, mode))
    }

    fn open_private_file(
        &mut self,
        path: &[u8],
        flags: u32,
        mode: u32,
    ) -> Result<i64, crate::linux::Pending> {
        use super::{Content, Descriptor, O_CLOEXEC, O_DIRECTORY, O_LARGEFILE, O_NOFOLLOW, O_PATH};
        use crate::subsystems::linux::inotify;
        const CREAT: u32 = 0x40;
        const EXCL: u32 = 0x80;
        const TRUNC: u32 = 0x200;
        let (parent, name) = self.private_child(path).expect("granted parent");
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
        let created = !self.exports.contains_key(path);
        if created && flags & CREAT == 0 {
            return Ok(-2);
        }
        if !created && flags & (CREAT | EXCL) == CREAT | EXCL {
            return Ok(-17);
        }
        if self.exports.get(path).is_some_and(|f| f.sealed.is_some()) {
            if flags & (3 | TRUNC) != 0 {
                return Ok(-1);
            }
            if super::protected::verified_view(&self.exports[path], self.integrity.as_ref())
                .is_err()
            {
                return Ok(-5);
            }
        }
        if flags & O_DIRECTORY != 0 {
            return Ok(if created { -2 } else { -20 });
        }
        // libcore opens AtomicFile with 0666. This named session grant has
        // a private creation mask of 0077 and a physical backing mode of 0600.
        let create_mode = if self.private_directories[parent].allowed.is_some() {
            mode & !0o077
        } else {
            mode
        };
        if created && create_mode & 0o7777 != 0o600 {
            return Err(crate::linux::Pending("criação requer modo privado 0600"));
        }
        if created && self.private_directories[parent].entries.len() >= 1024 {
            return Ok(-28);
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
            || (!created && self.exports[path].observed_inode != Some(key))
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
            owner: Some((SYSTEM_UID, SYSTEM_UID)),
            observed_inode: Some(key),
            system_mode: None,
            private_mode: self
                .exports
                .get(path)
                .and_then(|f| f.private_mode)
                .or(Some(0o100600)),
            sealed: self.exports.get(path).and_then(|f| f.sealed),
            transferable: false,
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
        let pending_replacement = path.strip_suffix(b".backup").is_some_and(|primary| {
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
        let super::Content::File(resource) = &desc.content else {
            return Ok(-22);
        };
        if !resource.private_regular() {
            return Err(crate::linux::Pending("fsync fora do arquivo privado"));
        }
        Ok(resource.file.sync_all().map_or_else(errno, |()| 0))
    }

    pub(in crate::subsystems::linux) fn private_write(&mut self, fd: i32, bytes: &[u8]) -> i64 {
        use std::io::{Seek, Write};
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
mod recovery_tests {
    use super::*;
    use crate::subsystems::linux::verity::IntegrityEnvironment;
    use std::{
        fs,
        os::unix::{fs::DirBuilderExt, process::ExitStatusExt},
        path::Path,
        process::Command,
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
                observed_inode: Some((stat.dev(), stat.ino())),
            },
        );
        table.private_directories.insert(
            USERS.to_vec(),
            PrivateDirectory {
                entries: BTreeSet::new(),
                allowed: Some([b"0.xml".to_vec(), b"0.xml.backup".to_vec()].into()),
            },
        );
        let stage = |table: &mut Descriptors, bytes: &[u8]| {
            let fd = table.private_open(PRIMARY, 0x41, 0o600).unwrap().unwrap() as i32;
            assert!(fd >= 3);
            assert_eq!(table.private_write(fd, bytes), bytes.len() as i64);
            assert_eq!(table.chmod_record(fd, 0o771), 0);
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
            let mut child = Command::new(std::env::current_exe().unwrap());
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
}
