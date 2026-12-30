//! Session-private working views of committed verity objects. Staging handles
//! live only in the admitted worker. The durable authority has separate handles.
use super::private_directory::SYSTEM;
use super::{Content, Descriptors, FileResource, O_DIRECTORY, O_PATH};
use crate::core::constants::android::storage as storage_paths;
use crate::subsystems::linux::verity::{IntegrityEnvironment, SealedObject};
use std::{
    collections::BTreeSet,
    fs::File,
    io::{self, Write},
    os::unix::fs::FileExt,
};

const USERS: &[u8] = b"/data/system/users";
pub(super) const USER_STATE: &[u8] = b"/data/system/users/0";
const MAX_BYTES: u64 = crate::core::contracts::bytes::mebibytes(1);

/// A file system_server rewrites through ResilientAtomicFile: the primary, the
/// name the previous contents keep meanwhile, the verified copy and the mode
/// the service gives both.
struct Record {
    primary: &'static [u8],
    backup: &'static [u8],
    reserve: &'static [u8],
    mode: u32,
}

const RECORDS: [Record; 4] = [
    Record {
        primary: b"/data/system/users/0.xml",
        backup: b"/data/system/users/0.xml.backup",
        reserve: b"/data/system/users/0.xml.reservecopy",
        mode: 0o771,
    },
    Record {
        primary: b"/data/system/users/userlist.xml",
        backup: b"/data/system/users/userlist.xml.backup",
        reserve: b"/data/system/users/userlist.xml.reservecopy",
        mode: 0o771,
    },
    Record {
        primary: storage_paths::PACKAGE_PRIMARY.as_bytes(),
        backup: storage_paths::PACKAGE_BACKUP.as_bytes(),
        reserve: storage_paths::PACKAGE_RESERVE.as_bytes(),
        mode: 0o660,
    },
    Record {
        primary: storage_paths::RESTRICTIONS_PRIMARY.as_bytes(),
        backup: storage_paths::RESTRICTIONS_BACKUP.as_bytes(),
        reserve: storage_paths::RESTRICTIONS_RESERVE.as_bytes(),
        mode: 0o660,
    },
];

impl Record {
    fn names(&self) -> [&'static [u8]; 3] {
        [self.primary, self.backup, self.reserve]
    }
}

fn record(path: &[u8]) -> Option<&'static Record> {
    RECORDS.iter().find(|record| record.names().contains(&path))
}

/// The record whose previous contents live at `path` during a rewrite.
pub(super) fn recovered_by(path: &[u8]) -> Option<&'static [u8]> {
    record(path)
        .filter(|record| record.backup == path)
        .map(|record| record.primary)
}

/// Names of the records directly inside one directory.
pub(super) fn record_names(parent: &[u8]) -> BTreeSet<Vec<u8>> {
    RECORDS
        .iter()
        .flat_map(Record::names)
        .filter_map(|path| path.strip_prefix(parent)?.strip_prefix(b"/"))
        .filter(|name| !name.contains(&b'/'))
        .map(<[u8]>::to_vec)
        .collect()
}

/// Committed records restored into a directory, and the seals they carry.
pub(super) struct Restored {
    pub(super) children: Vec<(Vec<u8>, File)>,
    seals: Vec<(Vec<u8>, SealedObject, u32)>,
}

/// Copy the committed records of one directory into it. The compositor supplies
/// a fresh working directory every session, so a name that already exists there
/// was never committed and refuses the grant.
pub(super) fn restore(
    authority: &IntegrityEnvironment,
    parent: &[u8],
    directory: &File,
    names: &BTreeSet<Vec<u8>>,
) -> io::Result<Restored> {
    let denied = || io::Error::from(io::ErrorKind::PermissionDenied);
    for name in names {
        match crate::platforms::private_files::open(directory, name, true, false, false) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(e),
            Ok(_) => return Err(denied()),
        }
    }
    let mut restored = Restored {
        children: Vec::new(),
        seals: Vec::new(),
    };
    for (path, digest, mode) in authority.records() {
        // A name no grant of this session can hold means a foreign store.
        record(path).ok_or_else(denied)?;
        let name = path
            .strip_prefix(parent)
            .and_then(|rest| rest.strip_prefix(b"/"));
        let Some(name) = name.filter(|name| names.contains(*name)) else {
            continue;
        };
        let bytes = authority.read(path)?;
        let mut writer = crate::platforms::private_files::open(directory, name, false, true, true)?;
        writer.write_all(&bytes)?;
        drop(writer);
        restored.children.push((
            name.to_vec(),
            crate::platforms::private_files::open(directory, name, true, false, false)?,
        ));
        restored.seals.push((path.to_vec(), digest, mode));
    }
    Ok(restored)
}

impl FileResource {
    pub(in crate::subsystems::linux) fn is_sealed(&self) -> bool {
        self.sealed.is_some()
    }
    pub(in crate::subsystems::linux) fn private_regular(&self) -> bool {
        self.private_mode.is_some_and(|m| m & 0o170000 == 0o100000)
    }
    /// A regular file of the system image that every process may read.
    pub(in crate::subsystems::linux) fn public_in_system(&self) -> bool {
        self.system_mode.is_some_and(|m| m & 0o170004 == 0o100004)
    }
}

fn snapshot(file: &File) -> io::Result<Vec<u8>> {
    let size = file.metadata()?.len();
    if size > MAX_BYTES {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut data = vec![0; size as usize];
    file.read_exact_at(&mut data, 0)?;
    if file.metadata()?.len() != size {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(data)
}

pub(super) fn verified_view(
    file: &FileResource,
    authority: Option<&IntegrityEnvironment>,
) -> io::Result<Vec<u8>> {
    let seal = file.sealed.ok_or(io::ErrorKind::InvalidData)?;
    let data = authority
        .ok_or(io::ErrorKind::InvalidData)?
        .verified(seal)?;
    if snapshot(&file.file)? != data {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(data)
}

impl Descriptors {
    pub(in crate::subsystems::linux) fn grant_user_records(
        &mut self,
        directory: File,
        authority: IntegrityEnvironment,
    ) -> io::Result<()> {
        let denied = || io::Error::from(io::ErrorKind::PermissionDenied);
        let domain = self.binder_domain().ok_or_else(denied)?;
        if !crate::platforms::process::is_initial_thread()
            || !domain.is_system_server()
            || self.integrity.is_some()
            || self.has_path(USERS)
        {
            return Err(denied());
        }
        domain.require_verity_policy()?;
        let mut volume = self
            .filesystem_by_path(b"/data/system")
            .map_err(|_| io::ErrorKind::InvalidData)?
            .ok_or(io::ErrorKind::NotFound)?;
        // Same Android volume as the parent snapshot. Only this private projection
        // permits mutations. The initial geometry remains reference fixture data.
        volume[80] &= !1;
        let zero = crate::platforms::private_files::open(&directory, b"0", true, false, false)?;
        use std::os::unix::fs::MetadataExt;
        let meta = zero.metadata()?;
        if !meta.is_dir()
            || meta.mode() & 0o7777 != 0o700
            || meta.uid() != directory.metadata()?.uid()
            || self.has_path(USER_STATE)
        {
            return Err(denied());
        }
        let allowed = record_names(USERS);
        let restored = restore(&authority, USERS, &directory, &allowed)?;
        self.publish_directory(USERS, directory, restored.children, Some(allowed))?;
        self.exports.get_mut(USERS).unwrap().private_mode = Some(0o40775);
        self.seal(restored.seals);
        self.filesystems.insert(USERS.to_vec(), volume);
        let zero_name = USER_STATE.to_vec();
        self.exports.insert(
            zero_name.clone(),
            FileResource {
                file: std::sync::Arc::new(zero),
                owner: Some((1000, 1000)),
                system_mode: None,
                private_mode: Some(0o40700),
                transferable: false,
                volume: None,
                sealed: None,
                observed_inode: Some((meta.dev(), meta.ino())),
            },
        );
        self.filesystems.insert(zero_name, volume);
        self.integrity = Some(authority);
        Ok(())
    }

    /// Restore what PackageManager committed and let it rewrite its settings.
    /// `/data/system` gains the listed names; the per-user directory, published
    /// with the user records, becomes writable for its own names.
    pub(super) fn restore_package_records(
        &mut self,
        system: &File,
    ) -> io::Result<(BTreeSet<Vec<u8>>, Restored)> {
        let authority = self
            .integrity
            .as_ref()
            .ok_or(io::ErrorKind::PermissionDenied)?;
        let user = self
            .exports
            .get(USER_STATE)
            .ok_or(io::ErrorKind::NotFound)?
            .file
            .try_clone()?;
        let names = record_names(SYSTEM);
        let of_system = restore(authority, SYSTEM, system, &names)?;
        let user_names = record_names(USER_STATE);
        let of_user = restore(authority, USER_STATE, &user, &user_names)?;
        self.publish_directory(USER_STATE, user, of_user.children, Some(user_names))?;
        self.seal(of_user.seals);
        Ok((names, of_system))
    }

    pub(super) fn seal_restored(&mut self, restored: Restored) {
        self.seal(restored.seals);
    }

    fn seal(&mut self, seals: Vec<(Vec<u8>, SealedObject, u32)>) {
        for (path, digest, mode) in seals {
            let file = self.exports.get_mut(&path).expect("restored entry");
            file.sealed = Some(digest);
            file.private_mode = Some(0o100000 | mode);
        }
    }

    pub(in crate::subsystems::linux) fn dup_record(
        &mut self,
        fd: i32,
        minimum: i32,
        cloexec: bool,
    ) -> Result<i64, crate::linux::Pending> {
        let Some(copy) = self.duplicate(fd, cloexec)? else {
            return Ok(-9);
        };
        if !(0..super::OPEN_FILES).contains(&minimum) {
            return Ok(-22);
        }
        let Some(next) = self.next_fd_from(minimum.max(3)) else {
            return Ok(-super::EMFILE);
        };
        self.publish_duplicate(next, copy);
        Ok(i64::from(next))
    }

    /// `dup3`. The descriptor that had the number is for the caller to close
    /// once the table is free.
    pub(in crate::subsystems::linux) fn dup_over(
        &mut self,
        fd: i32,
        number: i32,
        cloexec: bool,
    ) -> Result<(i64, Option<super::Descriptor>), crate::linux::Pending> {
        if fd == number {
            return Ok((-22, None));
        }
        if !(0..super::OPEN_FILES).contains(&number) {
            return Ok((-9, None));
        }
        let Some(copy) = self.duplicate(fd, cloexec)? else {
            return Ok((-9, None));
        };
        let replaced = self.unlink(number);
        self.publish_duplicate(number, copy);
        Ok((i64::from(number), replaced))
    }

    // A provisional Arc keeps the socket alive but does not name it.
    // Only count the guest number once all fallible checks have passed.
    fn publish_duplicate(&mut self, number: i32, copy: super::Descriptor) {
        if let Content::Inet(socket) = &copy.content {
            socket.retain();
        }
        self.opened.insert(number, copy);
    }

    fn duplicate(
        &self,
        fd: i32,
        cloexec: bool,
    ) -> Result<Option<super::Descriptor>, crate::linux::Pending> {
        let Some(original) = self.opened.get(&fd) else {
            return Ok(None);
        };
        let content = match &original.content {
            Content::UnixPackets(socket) => Content::UnixPackets(socket.clone()),
            Content::SharedMemory(region) => Content::SharedMemory(region.clone()),
            // The host end closes with the last number that names it.
            Content::Pipe(end, wake) => Content::Pipe(end.clone(), wake.clone()),
            Content::UnixStream(end) => Content::UnixStream(end.clone()),
            Content::Inet(socket) => Content::Inet(socket.clone()),
            Content::CharacterDevice(device) => Content::CharacterDevice(*device),
            Content::NetworkConfig(handle) => Content::NetworkConfig(handle.clone()),
            Content::File(resource)
                if self.is_stream(fd)
                    || resource.in_volume()
                    || resource.transferable
                    || resource.private_regular() && self.record_path(&original.name)
                    || (resource.private_mode.is_none()
                        && resource.sealed.is_none()
                        && original.status_flags & (3 | O_PATH | O_DIRECTORY) == 0
                        && resource.file.metadata().is_ok_and(|m| m.is_file())) =>
            {
                Content::File(resource.clone())
            }
            Content::File(_) => return Err(crate::linux::Pending("dup fora do cadastro privado")),
            _ => return Err(crate::linux::Pending("dup fora de arquivo privado")),
        };
        Ok(Some(super::Descriptor {
            content,
            name: original.name.clone(),
            offset: original.offset,
            cloexec,
            status_flags: original.status_flags,
        }))
    }

    pub(in crate::subsystems::linux) fn sendfile(
        &mut self,
        output: i32,
        input: i32,
        offset: Option<u64>,
        count: u64,
    ) -> Result<i64, crate::linux::Pending> {
        use std::io::{Seek, SeekFrom};
        let (Some(src), Some(dst)) = (self.opened.get(&input), self.opened.get(&output)) else {
            return Ok(-9);
        };
        let records = self.record_path(&src.name) && self.record_path(&dst.name);
        let siblings = match (self.private_child(&src.name), self.private_child(&dst.name)) {
            (Some((from, _)), Some((to, _))) => from == to,
            _ => false,
        };
        let volume = [src, dst]
            .iter()
            .all(|entry| matches!(&entry.content, Content::File(file) if file.in_volume()));
        // PackageInstaller reverse writes are the one import from a
        // transferred regular file. Never export a volume descriptor.
        let import = matches!(&src.content,Content::File(file) if file.transferable)
            && matches!(&dst.content,Content::File(file) if file.in_volume());
        if !(records || siblings || volume || import)
            || (src.status_flags | dst.status_flags) & O_PATH != 0
        {
            return Err(crate::linux::Pending(
                "sendfile fora de arquivos privados concedidos",
            ));
        }
        let (Content::File(source), Content::File(dest)) = (&src.content, &dst.content) else {
            return Ok(-9);
        };
        if src.status_flags & 3 == 1 || dst.status_flags & 3 == 0 || dest.sealed.is_some() {
            return Ok(-9);
        }
        if import {
            use std::os::unix::fs::MetadataExt;
            if let Err(errno) = self.writable_stage(output) {
                return Ok(errno);
            }
            if !crate::platforms::unix_rights::read_only_regular(&source.file).unwrap_or(false) {
                return Ok(-13);
            }
            let meta = source
                .file
                .metadata()
                .map_err(|_| crate::linux::Pending("sendfile source metadata"))?;
            if Some((meta.dev(), meta.ino())) == dest.observed_inode {
                return Ok(-22);
            }
        }
        if source.observed_inode == dest.observed_inode {
            return Ok(-22);
        }
        let source = source.file.clone();
        let at = match offset {
            Some(at) => at,
            None => (&*source)
                .stream_position()
                .map_err(|_| crate::linux::Pending("posição da fonte de sendfile"))?,
        };
        let mut bytes = vec![0; count.min(crate::core::contracts::bytes::kibibytes(64)) as usize];
        let read = self.read(input, &mut bytes, Some(at), |_| true)?;
        if read <= 0 {
            return Ok(read);
        }
        let n = self.private_write(output, &bytes[..read as usize]);
        if n > 0 && offset.is_none() {
            (&*source)
                .seek(SeekFrom::Start(at + n as u64))
                .map_err(|_| crate::linux::Pending("avanço da fonte de sendfile"))?;
        }
        Ok(n)
    }

    pub(in crate::subsystems::linux) fn verity_capable(&self, f: &FileResource) -> bool {
        f.sealed.is_some()
            || self.integrity.is_some()
                && self
                    .exports
                    .iter()
                    .any(|(path, e)| self.record_path(path) && e.observed_inode == f.observed_inode)
    }

    pub(super) fn record_path(&self, path: &[u8]) -> bool {
        self.integrity.is_some() && record(path).is_some()
    }

    fn update_open_inode(&mut self, path: &[u8], mode: u32, sealed: Option<SealedObject>) {
        let resource = self.exports.get_mut(path).expect("registered entry");
        resource.private_mode = Some(mode);
        resource.sealed = sealed;
        for fd in self.opened.values_mut() {
            if let Content::File(f) = &mut fd.content
                && f.observed_inode == resource.observed_inode
            {
                f.private_mode = Some(mode);
                f.sealed = sealed;
            }
        }
    }

    /// fchmod to the one mode the owning service settles on for the file.
    pub(in crate::subsystems::linux) fn chmod_private(&mut self, fd: i32, mode: u32) -> i64 {
        let Some(d) = self.opened.get(&fd) else {
            return -9;
        };
        if d.status_flags & O_PATH != 0 {
            return -9;
        }
        let Content::File(f) = &d.content else {
            return -1;
        };
        let settled = match record(&d.name) {
            Some(record) if self.integrity.is_some() => Some(record.mode),
            _ => super::package_state::settled_mode(&d.name),
        };
        if settled != Some(mode)
            || !f.private_regular()
            || f.sealed.is_some()
            || !self
                .exports
                .get(&d.name)
                .is_some_and(|current| current.observed_inode == f.observed_inode)
        {
            return -1;
        }
        let path = d.name.clone();
        self.update_open_inode(&path, 0o100000 | mode, None);
        0
    }

    pub(in crate::subsystems::linux) fn enable_verity(&mut self, fd: i32) -> i64 {
        let Some(d) = self.opened.get(&fd) else {
            return -9;
        };
        let Content::File(f) = &d.content else {
            return -25;
        };
        if !self.record_path(&d.name) || !f.private_regular() {
            return -13;
        }
        if d.status_flags & O_PATH != 0 || d.status_flags & 3 == 1 {
            return -9;
        }
        if f.sealed.is_some() {
            return -17;
        }
        let has_writer = self.opened.values().any(|desc| {
            desc.status_flags & 3 != 0 && matches!(&desc.content, Content::File(other) if other.observed_inode == f.observed_inode)
        });
        if has_writer {
            return -26;
        }
        let mode = f.private_mode.unwrap();
        if mode & 0o200 == 0
            || !self
                .exports
                .get(&d.name)
                .is_some_and(|current| current.observed_inode == f.observed_inode)
        {
            return -13;
        }
        let Ok(data) = snapshot(&f.file) else {
            return -5;
        };
        let path = d.name.clone();
        // ResilientAtomicFile unlinks its old backup after fsync but before
        // enabling verity. On reopen this recovery name must remain visible
        // until the new primary and its measurement have been committed.
        let retire = record(&path)
            .filter(|record| record.primary == path && !self.exports.contains_key(record.backup))
            .map(|record| record.backup);
        let Ok(object) =
            self.integrity
                .as_mut()
                .unwrap()
                .replace_and_retire(&path, &data, mode & 0o777, retire)
        else {
            return -5;
        };
        self.update_open_inode(&path, mode, Some(object));
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
        sync::Arc,
    };

    #[test]
    fn bit_tube_dup_keeps_the_socket_until_last_close() {
        use crate::platforms::packet_stream::PacketStream;
        let mut table = Descriptors::new();
        let [rx, tx] = table
            .publish_packet_pair(PacketStream::pair().unwrap(), 0o2004000)
            .unwrap();
        let weak = Arc::downgrade(&table.unix_packets(rx).unwrap().0);
        let copy = table.dup_record(rx, 0, false).unwrap() as i32;
        assert_eq!(table.fcntl(rx, 1), Ok(1));
        assert_eq!(table.fcntl(copy, 1), Ok(0));
        assert!(table.binder_file(copy).is_none());
        assert_eq!(table.set_status_flags(copy, 0), Ok(0));
        assert_eq!(table.fcntl(rx, 3), Ok(2));
        assert_eq!(table.fcntl(tx, 3), Ok(0o4002));
        assert_eq!(table.close(rx), 0);
        assert_eq!(table.dup_record(rx, 0, false), Ok(-9));
        assert!(Arc::ptr_eq(
            &weak.upgrade().unwrap(),
            &table.unix_packets(copy).unwrap().0
        ));
        assert_eq!(table.close(copy), 0);
        assert!(weak.upgrade().is_none());
    }

    #[test]
    fn a_pipe_ends_with_the_last_copy_of_its_writer() {
        let mut table = Descriptors::new();
        let (read, write) = std::io::pipe().unwrap();
        let mut reader = File::from(std::os::fd::OwnedFd::from(read));
        let writer = table.publish_pipe_end(write.into(), 0, 1).unwrap();
        let copy = table.dup_record(writer, 0, true).unwrap() as i32;
        assert_eq!(table.fcntl(copy, 3), Ok(1));
        assert_eq!(table.close(writer), 0);
        std::io::Write::write_all(
            &mut File::from(table.pipe_end(copy).unwrap().0.try_clone().unwrap()),
            b"x",
        )
        .unwrap();
        assert_eq!(table.close(copy), 0);
        let mut left = Vec::new();
        std::io::Read::read_to_end(&mut reader, &mut left).unwrap();
        assert_eq!(left, b"x");
    }

    #[test]
    fn a_standard_stream_moves_away_and_comes_back() {
        let mut table = Descriptors::new();
        table.inherit_streams().unwrap();
        // What a library that logs its own output does.
        let saved = table.dup_record(1, 0, false).unwrap() as i32;
        assert!(table.is_stream(1) && table.is_stream(saved));
        let (_read, write) = std::io::pipe().unwrap();
        let writer = table.publish_pipe_end(write.into(), 0, 1).unwrap();
        let (number, replaced) = table.dup_over(writer, 1, false).unwrap();
        assert!(number == 1 && replaced.is_some());
        assert!(table.pipe_end(1).is_some() && !table.is_stream(1));
        assert_eq!(table.close(writer), 0);
        assert!(table.pipe_end(1).is_some());
        assert_eq!(table.dup_over(saved, 1, true).unwrap().0, 1);
        assert!(table.is_stream(1) && table.fcntl(1, 1) == Ok(1));
        for (from, to, error) in [(1, 1, -22), (99, 1, -9), (1, -1, -9), (1, i32::MAX, -9)] {
            assert_eq!(table.dup_over(from, to, false).unwrap().0, error);
        }
        assert!(table.is_stream(1));
    }

    #[test]
    fn a_shared_file_keeps_its_access_and_place() {
        let path = std::env::temp_dir().join(format!("aether-shared-{}", std::process::id()));
        fs::write(&path, b"0123456789").unwrap();
        let (mut giver, mut taker) = (Descriptors::new(), Descriptors::new());
        let read = File::open(&path).unwrap();
        let fd = giver.publish_transferred(vec![read], true).unwrap()[0];
        let mut buffer = [0; 4];
        assert_eq!(giver.read(fd, &mut buffer, None, |_| true), Ok(4));
        let shared = Arc::try_unwrap(giver.shareable(fd).unwrap()).unwrap();
        let taken = taker.publish_shared(shared).unwrap().unwrap();
        assert_eq!(taker.read(taken, &mut buffer, None, |_| true), Ok(4));
        assert_eq!(&buffer, b"4567");
        assert_eq!(taker.fcntl(taken, 3).unwrap() & 3, 0);
        // The guest reads alone, and the host could write.
        let both = File::options().read(true).write(true).open(&path).unwrap();
        let fd = giver.publish_transferred(vec![both], true).unwrap()[0];
        assert!(giver.shareable(fd).is_none());
        // A file of the system goes only if every app may read it.
        let system = |table: &mut Descriptors, mode| {
            let file = File::open(&path).unwrap();
            let fd = table.publish_transferred(vec![file], true).unwrap()[0];
            let Content::File(resource) = &mut table.opened.get_mut(&fd).unwrap().content else {
                unreachable!()
            };
            (resource.transferable, resource.system_mode) = (false, Some(mode));
            table.shareable(fd).is_some()
        };
        assert!(system(&mut giver, 0o100644));
        assert!(!system(&mut giver, 0o100640) && !system(&mut giver, 0o40755));
        // Neither a folder nor a sealed file nor what is not open.
        let folder = File::open(std::env::temp_dir()).unwrap();
        let fd = giver.publish_transferred(vec![folder], true).unwrap()[0];
        assert!(giver.shareable(fd).is_none() && giver.shareable(99).is_none());

        let (read, write) = std::io::pipe().unwrap();
        let write = giver.publish_pipe_end(write.into(), 0, 1).unwrap();
        let shared = Arc::try_unwrap(giver.shareable(write).unwrap()).unwrap();
        let taken = taker.publish_shared(shared).unwrap().unwrap();
        assert_eq!(taker.fcntl(taken, 3), Ok(1));
        assert!(taker.pipe_end(taken).is_some());
        drop(read);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn binder_dup_preserves_open_description_without_granting_reexport() {
        let mut table = Descriptors::new();
        let open = || File::open(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).unwrap();
        let original = table.grant_binder_file(open()).unwrap();
        let reference = Arc::downgrade(&table.binder_file(original).unwrap());
        let copy = table.dup_record(original, 0, true).unwrap() as i32;
        assert!(table.opened[&copy].cloexec);
        let bytes = fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).unwrap();
        let mut buf = [0; 4];
        for (n, fd) in [original, copy].into_iter().enumerate() {
            assert!(table.binder_file(fd).is_some());
            assert_eq!(table.read(fd, &mut buf, None, |_| true), Ok(4));
            assert_eq!(buf, bytes[n * 4..n * 4 + 4]);
            assert_eq!(table.close(fd), 0);
        }
        assert!(reference.upgrade().is_none());
        let received = table.publish_transferred(vec![open()], true).unwrap()[0];
        assert_eq!(received, original);
        let alias = table.dup_record(received, 0, true).unwrap() as i32;
        assert!(table.binder_file(alias).is_none());
        assert!(table.binder_file(received).is_none());
    }

    #[test]
    fn seal_excludes_writers_and_rechecks_each_read_through_existing_aliases() {
        let root =
            std::env::temp_dir().join(format!("aether-private-verity-{}", std::process::id()));
        fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
        struct Cleanup(std::path::PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                fs::remove_dir_all(&self.0).unwrap();
            }
        }
        let _cleanup = Cleanup(root.clone());
        for name in ["anchor", "objects"] {
            fs::DirBuilder::new()
                .mode(0o700)
                .create(root.join(name))
                .unwrap();
        }
        let mut table = Descriptors::new();
        table.integrity = Some(
            IntegrityEnvironment::create(
                File::open(root.join("anchor")).unwrap(),
                File::open(root.join("objects")).unwrap(),
            )
            .unwrap(),
        );
        let path = b"/data/system/users/0.xml";
        let backing = root.join("working");
        let mut writer = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&backing)
            .unwrap();
        writer.write_all(b"catalog").unwrap();
        let meta = writer.metadata().unwrap();
        let resource = FileResource {
            file: Arc::new(File::open(&backing).unwrap()),
            system_mode: None,
            private_mode: Some(0o100771),
            owner: Some((1000, 1000)),
            sealed: None,
            transferable: false,
            volume: None,
            observed_inode: Some((meta.dev(), meta.ino())),
        };
        let reader = super::super::Descriptor {
            content: Content::File(resource.clone()),
            name: path.to_vec(),
            offset: 0,
            cloexec: true,
            status_flags: 0,
        };
        table.exports.insert(path.to_vec(), resource.clone());
        table.opened.insert(3, reader);
        let alias = table.dup_record(3, 9, true).unwrap() as i32;
        table.opened.insert(
            4,
            super::super::Descriptor {
                content: Content::File(FileResource {
                    file: Arc::new(writer),
                    ..resource
                }),
                name: path.to_vec(),
                offset: 0,
                cloexec: true,
                status_flags: 2,
            },
        );
        // An app may answer with its reader, never with a writer.
        assert!(table.private_reader(3).is_some());
        assert!(table.private_reader(alias).is_some());
        assert!(table.private_reader(4).is_none());
        assert!(table.private_reader(42).is_none());
        assert_eq!(table.enable_verity(42), -9);
        assert_eq!(table.enable_verity(alias), -26);
        assert_eq!(table.close(4), 0);
        assert_eq!(table.enable_verity(alias), 0);
        assert_eq!(table.enable_verity(3), -17);
        assert!(table.private_reader(3).is_none());
        assert!(table.transferable_file(3).is_none());
        assert!(table.mapping_source(alias).is_none());
        assert_eq!(table.private_write(3, b"evil"), -9);
        let mut buf = [0; 3];
        assert_eq!(table.read(3, &mut buf, None, |v| v == b"cat"), Ok(3));
        assert_eq!(table.read(alias, &mut buf, None, |v| v == b"alo"), Ok(3));
        let object = fs::read_dir(root.join("objects"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .find(|path| {
                path.file_name()
                    .unwrap()
                    .as_encoded_bytes()
                    .starts_with(b"b-")
            })
            .unwrap();
        fs::write(&object, b"altered").unwrap();
        assert_eq!(
            table.read(alias, &mut buf, Some(0), |_| panic!(
                "corrupt authority object"
            )),
            Ok(-5)
        );
        fs::write(object, b"catalog").unwrap();
        fs::write(backing, b"changed").unwrap();
        assert_eq!(
            table.read(alias, &mut buf, None, |_| panic!("unverified bytes")),
            Ok(-5)
        );
        let authority = table.integrity.as_mut().unwrap();
        let backup = b"/data/system/users/0.xml.backup";
        authority.change_name(path, Some(backup)).unwrap();
        assert!(authority.read(path).is_err());
        assert_eq!(authority.read(backup).unwrap(), b"catalog");
        authority.change_name(backup, None).unwrap();
        assert!(authority.read(backup).is_err());
    }

    #[test]
    fn dup_allows_readonly_regular_export_only() {
        let root = std::env::temp_dir().join(format!(
            "aether-dup-export-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        let apk = root.join("base.apk");
        fs::write(&apk, b"PK\x03\x04test").unwrap();
        let mut table = Descriptors::new();
        let make = |file: File, private_mode: Option<u32>, status_flags: u32| {
            super::super::Descriptor {
                content: Content::File(FileResource {
                    file: Arc::new(file),
                    owner: Some((1000, 1000)),
                    system_mode: Some(0o100644),
                    private_mode,
                    transferable: false,
                    sealed: None,
                    volume: None,
                    observed_inode: None,
                }),
                name: b"/data/app/~~test/base.apk".to_vec(),
                offset: 0,
                cloexec: true,
                status_flags,
            }
        };
        table.opened.insert(10, make(File::open(&apk).unwrap(), None, 0));
        table.opened.insert(11, make(File::open(&apk).unwrap(), None, 2)); // O_RDWR
        table.opened.insert(12, make(File::open(&apk).unwrap(), None, O_PATH));
        table.opened.insert(13, make(File::open(&root).unwrap(), None, 0)); // directory
        table
            .opened
            .insert(14, make(File::open(&apk).unwrap(), Some(0o100600), 0)); // private outside record

        let dup = table.dup_record(10, 20, true).unwrap();
        assert_eq!(dup, 20);
        for refused_fd in [11, 12, 13, 14] {
            assert!(table.dup_record(refused_fd, 30, true).is_err(), "fd={refused_fd}");
        }
        fs::remove_dir_all(root).unwrap();
    }
}
