//! The `/data` volume of the session, shared with the services that prepare it.
//!
//! Each inode carries its Android identity. Every call is checked against it
//! the way Linux does: permission bits first, then the session's SELinux
//! policy. The paths other grants own keep their own rules and come first.
mod mutation;
mod opening;
mod publication;
mod recovery;
mod shared;

use super::{
    Content, Descriptor, Descriptors, FileResource, O_CLOEXEC, O_DIRECTORY, O_LARGEFILE,
    O_NOFOLLOW, O_PATH,
};
use crate::{
    platforms::private_files::{self, Entry, LockKind, RecordLock},
    subsystems::{
        android::inode::{Identity, deleted_name, is_deleted_name},
        linux::{Pending, errno, inotify, memory::MappingSource},
    },
};
use opening::{external_storage, file_access, inode, open_host, package_directory, scoped};
#[cfg(test)]
use publication::{apk_tree_child, published_apk_entry};
use std::{
    borrow::Cow,
    cell::RefCell,
    collections::BTreeMap,
    fs::{File, Metadata},
    io,
    os::unix::fs::MetadataExt,
    sync::{Arc, Mutex},
};

const ROOT: &[u8] = b"/data/";
// The reference binds the credential storage of the first user here.
const USER_BIND: (&[u8], &[u8]) = (b"user/0", b"data");

const UID: u32 = 1000;
// What ZygoteInit gives system_server.
const GROUPS: [u32; 26] = [
    1001, 1002, 1003, 1004, 1005, 1006, 1007, 1008, 1009, 1010, 1018, 1021, 1023, 1024, 1032, 1065,
    3001, 3002, 3003, 3005, 3006, 3007, 3009, 3010, 3011, 3012,
];
const UMASK: u32 = 0o077;
// Shared user, cache and shared app gids, as ProcessList.computeGidsForProcess.
const EVERYBODY: u32 = 9997;

/// Who acts on the volume: the DAC identity of the process and the MLS level
/// SELinux gives the inodes it creates.
struct Credentials {
    uid: u32,
    groups: Vec<u32>,
    level: String,
}

impl Credentials {
    fn system() -> Self {
        Self {
            uid: UID,
            groups: GROUPS.to_vec(),
            level: "s0".into(),
        }
    }

    /// An app of user 0. Its primary gid is its uid.
    fn app(uid: u32, level: &str) -> Self {
        Self {
            uid,
            groups: vec![uid + 10000, uid + 40000, EVERYBODY],
            level: level.into(),
        }
    }

    fn member(&self, gid: u32) -> bool {
        gid == self.uid || self.groups.contains(&gid)
    }
}

/// Guest prefixes of an app volume and the private directory each names.
type Scope = Vec<(Vec<u8>, ScopeRoot)>;

// Both credential aliases and the shared mount already have a pin in
// their respective Volume. Only device storage names a different root.
enum ScopeRoot {
    Volume,
    Device(File),
}

impl ScopeRoot {
    fn directory<'a>(&'a self, volume: &'a File) -> &'a File {
        match self {
            Self::Volume => volume,
            Self::Device(file) => file,
        }
    }
}

// SELinux classes and permission numbers minus one, as the reference selinuxfs.
const FILE: u16 = 6;
const DIRECTORY: u16 = 8;
const READ: u32 = 1 << 1;
const WRITE: u32 = 1 << 2;
const CREATE: u32 = 1 << 3;
const GETATTR: u32 = 1 << 4;
const SETATTR: u32 = 1 << 5;
const LOCK: u32 = 1 << 6;
const RELABEL_FROM: u32 = 1 << 7;
const RELABEL_TO: u32 = 1 << 8;
const APPEND: u32 = 1 << 9;
const MAP: u32 = 1 << 10;
const UNLINK: u32 = 1 << 11;
const RENAME: u32 = 1 << 13;
const OPEN: u32 = 1 << 18;
const ADD_NAME: u32 = 1 << 25;
const REMOVE_NAME: u32 = 1 << 26;
const REPARENT: u32 = 1 << 27;
const SEARCH: u32 = 1 << 28;
const RMDIR: u32 = 1 << 29;

const SETGID: u32 = 0o2000;
const STICKY: u32 = 0o1000;
// A session file never grows past this, whatever the host has left.
const MAX_FILE_SIZE: u64 = 1 << 30;

const O_CREAT: u32 = 0x40;
const O_EXCL: u32 = 0x80;
const O_TRUNC: u32 = 0x200;
const O_APPEND: u32 = 0x400;
const O_NONBLOCK: u32 = 0x800;
const O_SYNC: u32 = 0x10_1000;

const EPERM: i64 = -1;
const ENOENT: i64 = -2;
const EIO: i64 = -5;
const EBADF: i64 = -9;
const EACCES: i64 = -13;
const EEXIST: i64 = -17;
const ENOTDIR: i64 = -20;
const EISDIR: i64 = -21;
const EINVAL: i64 = -22;
const EFBIG: i64 = -27;
const ELOOP: i64 = -40;

/// A result or the negative errno the guest sees.
type Outcome<T> = Result<T, i64>;
/// The access vector of the caller over a label and class.
type Policy = Box<dyn Fn(&str, u16) -> io::Result<u32> + Send>;

/// What an open file of the volume remembers: the names of a directory, read
/// once so that removing them does not move the ones still to be listed.
pub(super) type Listing = Arc<Mutex<Option<Listed>>>;

/// A directory read takes a cheap, immutable view. Rewind replaces the slot
/// shared by duplicate descriptors, never the names of an outstanding view.
/// Cursors stay on the descriptors and advance only after copy to the guest.
#[derive(Clone)]
pub(super) struct Listed(Arc<Vec<(Vec<u8>, bool)>>);

impl<'a> IntoIterator for &'a Listed {
    type Item = &'a (Vec<u8>, bool);
    type IntoIter = std::slice::Iter<'a, (Vec<u8>, bool)>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

#[derive(Clone)]
pub(super) enum Backing {
    Direct(Listing),
    // A file of the storage that the apps share.
    Shared(Listing),
    // The exported directory owns selected names. SQLite journals live in
    // the volume. Pin the other directory for sync only, never for getdents,
    // fchmod, transfer, or relative path resolution.
    SystemDirectory(Arc<File>),
}

pub(super) struct Volume {
    root: File,
    credentials: Credentials,
    // Some for an app: only its own private directories are reachable.
    scope: Option<Scope>,
    // Some for the storage that the apps share.
    shared: Option<shared::Access>,
    // Where the writer locks of an app live, when not in `root`.
    locks: Option<File>,
    recovery: RefCell<recovery::Index>,
    apk_reader: bool,
    filesystem: [u8; 120],
    policy: Policy,
    vectors: RefCell<[BTreeMap<String, u32>; 2]>,
}

impl Volume {
    /// `struct statfs` of arm64: the type and flags of the reference, over the
    /// room that this Mac has now.
    fn filesystem(&self) -> [u8; 120] {
        let mut info = self.filesystem;
        match private_files::space(&self.root) {
            Ok(space) => {
                for (at, value) in [
                    (8, space.block),
                    (16, space.blocks),
                    (24, space.free),
                    (32, space.available),
                    (40, space.files),
                    (48, space.free_files),
                    (72, space.block),
                ] {
                    info[at..at + 8].copy_from_slice(&value.to_le_bytes());
                }
            }
            // No room, rather than the room of another machine.
            Err(error) => {
                eprintln!("linux: statfs do volume: {error}");
                info[16..56].fill(0);
            }
        }
        info
    }
}

struct Directory<'a> {
    file: DirectoryFile<'a>,
    identity: Identity,
}

// A volume root or an open APK directory already has an owner throughout
// lookup. Borrow that pin without touching its cursor. Each descended
// directory must instead outlive the drop of the preceding component.
enum DirectoryFile<'a> {
    Borrowed(&'a File),
    Owned(File),
}

impl std::ops::Deref for DirectoryFile<'_> {
    type Target = File;

    fn deref(&self) -> &File {
        match self {
            Self::Borrowed(file) => file,
            Self::Owned(file) => file,
        }
    }
}

struct Found {
    entry: Entry,
    identity: Identity,
}

impl Found {
    fn is_directory(&self) -> bool {
        self.entry.metadata.is_dir()
    }

    fn class(&self) -> u16 {
        if self.is_directory() { DIRECTORY } else { FILE }
    }
}

/// What stat reports of an inode of the volume.
pub(in crate::subsystems::linux) struct Status {
    pub(in crate::subsystems::linux) metadata: Metadata,
    pub(in crate::subsystems::linux) owner: (u32, u32),
    /// With the type bits.
    pub(in crate::subsystems::linux) mode: u32,
}

fn status(metadata: Metadata, identity: &Identity) -> Status {
    let kind = if metadata.is_dir() { 0o40000 } else { 0o100000 };
    Status {
        owner: (identity.uid, identity.gid),
        mode: kind | identity.mode,
        metadata,
    }
}

fn host(error: io::Error) -> i64 {
    // Another spelling of a name is a name Android does not have.
    if error.kind() == io::ErrorKind::AlreadyExists && error.raw_os_error().is_none() {
        return ENOENT;
    }
    -errno::of(&error)
}

/// Linux answers with the outcome either way.
fn settle(outcome: Outcome<i64>) -> i64 {
    outcome.unwrap_or_else(|errno| errno)
}

impl Volume {
    fn require(&self, label: &str, class: u16, access: u32) -> Outcome<()> {
        // artd may inspect installed code only. Even an upstream allow
        // for creating oat directories does not grant mutations here.
        if self.apk_reader {
            let available = match (label, class) {
                ("u:object_r:system_data_root_file:s0" | APK_DATA, DIRECTORY) => SEARCH | GETATTR,
                (APK_DATA, FILE) => READ | GETATTR | OPEN | MAP,
                _ => 0,
            };
            if available == 0 || access & !available != 0 {
                return Err(EACCES);
            }
        }
        // Keep label lookups borrowed and scoped to this volume. The two
        // classes used here must never share a vector. Ask the policy
        // directly for any other class, without caching an ambiguous key.
        let slot = match class {
            FILE => Some(0),
            DIRECTORY => Some(1),
            _ => None,
        };
        let known = slot.and_then(|i| self.vectors.borrow()[i].get(label).copied());
        let vector = match known {
            Some(vector) => vector,
            None => {
                let vector = (self.policy)(label, class).map_err(|_| EIO)?;
                if let Some(i) = slot {
                    self.vectors.borrow_mut()[i].insert(label.to_owned(), vector);
                }
                vector
            }
        };
        if vector & access == access {
            return Ok(());
        }
        if crate::linux::trace_enabled() {
            eprintln!("linux: policy denies {access:#x} of class {class} on {label}");
        }
        Err(EACCES)
    }

    /// `wanted` in the rwx bits of the caller's class of the owner.
    fn permit(&self, identity: &Identity, wanted: u32) -> Outcome<()> {
        // The FUSE daemon of r1 decides by path, not by the mode it reports.
        if self.shared.is_some() {
            return Ok(());
        }
        // No DAC_OVERRIDE for artd. Require traversal/read as other.
        let shift = if self.apk_reader {
            0
        } else if identity.uid == self.credentials.uid {
            6
        } else if self.credentials.member(identity.gid) {
            3
        } else {
            0
        };
        if identity.mode >> shift & wanted == wanted {
            Ok(())
        } else {
            Err(EACCES)
        }
    }

    /// What Android sees of an open inode: what it recorded, or what FUSE
    /// reports for everything.
    fn identity(&self, file: &File) -> Outcome<Identity> {
        if self.shared.is_some() {
            return Ok(shared::identity(file.metadata().map_err(host)?.is_dir()));
        }
        Identity::of(file).map_err(host)
    }

    // A pin preserves inode identity, not credentials or access rights.
    // Both borrowed and freshly opened directories pass through these checks.
    fn enter<'a>(&self, file: DirectoryFile<'a>) -> Outcome<Directory<'a>> {
        let identity = self.identity(&file)?;
        self.permit(&identity, 1)?;
        self.require(&identity.label, DIRECTORY, SEARCH)?;
        Ok(Directory { file, identity })
    }
}

/// The mount point itself.
const APK_DATA: &str = "u:object_r:apk_data_file:s0";
const APK_TEMP: &str = "u:object_r:apk_tmp_file:s0";

fn split_last(path: &[u8]) -> Option<(&[u8], &[u8])> {
    let slash = path.iter().rposition(|b| *b == b'/')?;
    Some((&path[..slash], &path[slash + 1..]))
}

// The ABI directories NativeLibraryHelper may create under lib/.
const ABIS: [&[u8]; 4] = [b"arm64", b"arm", b"x86_64", b"x86"];

impl FileResource {
    pub(in crate::subsystems::linux) fn in_volume(&self) -> bool {
        self.volume_listing().is_some()
    }

    fn in_shared_storage(&self) -> bool {
        matches!(self.volume, Some(Backing::Shared(_)))
    }

    fn unlinked(&self) -> bool {
        self.file.metadata().is_ok_and(|now| now.nlink() == 0)
    }

    pub(super) fn volume_listing(&self) -> Option<&Listing> {
        match &self.volume {
            Some(Backing::Direct(listing) | Backing::Shared(listing)) => Some(listing),
            _ => None,
        }
    }

    /// What fstat reports, as any process of the session left it.
    pub(in crate::subsystems::linux) fn volume_status(&self) -> Result<Status, i64> {
        let metadata = self.file.metadata().map_err(host)?;
        let identity = if self.in_shared_storage() {
            shared::identity(metadata.is_dir())
        } else {
            Identity::of(&self.file).map_err(host)?
        };
        Ok(status(metadata, &identity))
    }
}

impl Descriptors {
    // Only the pre-existing directories of the signed fixture. No volume,
    // child lookup, write grant or mount is handed to the app.
    pub(in crate::subsystems::linux) fn publish_probe_cache(
        &mut self,
        dir: File,
        path: &[u8],
    ) -> io::Result<()> {
        let domain = self
            .binder_domain()
            .ok_or(io::ErrorKind::PermissionDenied)?;
        let id = Identity::of(&dir)?;
        let (package, label) = match domain.uid() {
            10009 => (
                domain
                    .probe_package()
                    .ok_or(io::ErrorKind::PermissionDenied)?,
                "u:object_r:app_data_file:s0:c9,c256,c512,c768",
            ),
            10010 => (
                "dev.aether.home",
                "u:object_r:app_data_file:s0:c10,c256,c512,c768",
            ),
            _ => return Err(io::ErrorKind::PermissionDenied.into()),
        };
        if (domain.uid() == 10010 && !path.starts_with(b"/data/user_de/"))
            || id.gid != domain.uid() + 10000
            || !dir.metadata()?.is_dir()
            || id.uid != domain.uid()
            || id.mode != 0o2771
            || id.label != label
        {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        domain.require_initial_access(&id.label, DIRECTORY, SEARCH | GETATTR)?;
        if !["user", "user_de"].iter().any(|root| {
            ["cache", "code_cache"]
                .iter()
                .any(|name| path == format!("/data/{root}/0/{package}/{name}").as_bytes())
        }) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        self.publish(path, dir, Some((id.uid, id.gid)))?;
        self.exports
            .get_mut(path)
            .expect("published cache")
            .system_mode = Some(0o40000 | id.mode);
        Ok(())
    }

    /// The whole /data volume, not an app's private directories.
    pub(super) fn has_data_volume(&self) -> bool {
        self.volume
            .as_ref()
            .is_some_and(|volume| volume.scope.is_none())
    }

    /// Admit system_server or restrict the artd endpoint to published code.
    pub(in crate::subsystems::linux) fn grant_volume(&mut self, root: File) -> io::Result<()> {
        let denied = || io::Error::from(io::ErrorKind::PermissionDenied);
        let domain = self
            .binder_domain()
            .filter(|domain| (domain.is_system_server() && domain.uid() == UID) || domain.is_artd())
            .ok_or_else(denied)?;
        let apk_reader = domain.is_artd();
        let mut filesystem = self
            .filesystem_by_path(b"/data/system")
            .map_err(|_| io::ErrorKind::InvalidData)?
            .ok_or(io::ErrorKind::NotFound)?;
        filesystem[80] &= !1; // The same volume, no longer read-only.
        let policy: Policy = Box::new(move |label, class| {
            let tid = crate::subsystems::linux::threads::tid()
                .map_err(|_| io::ErrorKind::PermissionDenied)?;
            domain.access_vector(tid, label, class)
        });
        if !apk_reader {
            // An old writer may still own mapped fragments. All writable
            // admissions (including fallback profiles) honor the same lock.
            crate::platforms::memory::file::lock_exclusive(std::os::fd::AsFd::as_fd(&root))?;
        }
        self.attach_volume(root, filesystem, policy, apk_reader)
    }

    /// The credential and device private directories of the admitted app,
    /// under its own uid, groups and MLS level. No other path of /data
    /// becomes reachable through them, and the policy still decides.
    pub(in crate::subsystems::linux) fn grant_app_data(
        &mut self,
        credential: File,
        device: File,
        filesystem: [u8; 120],
    ) -> io::Result<()> {
        let denied = || io::Error::from(io::ErrorKind::PermissionDenied);
        let domain = self
            .binder_domain()
            .filter(|domain| domain.is_activity_probe())
            .ok_or_else(denied)?;
        let package = domain.probe_package().ok_or_else(denied)?;
        let uid = domain.uid();
        let level = domain
            .security_context()
            .splitn(4, ':')
            .nth(3)
            .ok_or_else(denied)?;
        let label = format!("u:object_r:app_data_file:{level}");
        for directory in [&credential, &device] {
            let metadata = directory.metadata()?;
            let id = Identity::of(directory)?;
            if !metadata.is_dir()
                || metadata.mode() & 0o7777 != 0o700
                || (id.uid, id.gid, id.mode) != (uid, uid, 0o700)
                || id.label != label
            {
                return Err(denied());
            }
        }
        domain.require_initial_access(&label, DIRECTORY, SEARCH | GETATTR | WRITE | ADD_NAME)?;
        let credentials = Credentials::app(uid, level);
        let policy: Policy = Box::new(move |label, class| {
            let tid = crate::subsystems::linux::threads::tid()
                .map_err(|_| io::ErrorKind::PermissionDenied)?;
            domain.access_vector(tid, label, class)
        });
        self.attach_app_volume(credential, device, package, credentials, filesystem, policy)
    }

    #[cfg(test)]
    pub(super) fn attach_test_app_volume(
        &mut self,
        credential: File,
        device: File,
        package: &str,
        rights: u32,
    ) {
        let credentials = Credentials::app(10009, "s0:c9,c256,c512,c768");
        let policy: Policy = Box::new(move |_, _| Ok(rights));
        self.attach_app_volume(credential, device, package, credentials, [0; 120], policy)
            .unwrap();
    }

    // The credential directory answers for both of its Android names.
    fn attach_app_volume(
        &mut self,
        credential: File,
        device: File,
        package: &str,
        credentials: Credentials,
        filesystem: [u8; 120],
        policy: Policy,
    ) -> io::Result<()> {
        let scope = vec![
            (
                format!("/data/user/0/{package}").into_bytes(),
                ScopeRoot::Volume,
            ),
            (
                format!("/data/data/{package}").into_bytes(),
                ScopeRoot::Volume,
            ),
            (
                format!("/data/user_de/0/{package}").into_bytes(),
                ScopeRoot::Device(device),
            ),
        ];
        self.attach_volume(credential, filesystem, policy, false)?;
        let volume = self.volume.as_mut().expect("attached app volume");
        volume.credentials = credentials;
        volume.scope = Some(scope);
        Ok(())
    }

    #[cfg(test)]
    pub(super) fn attach_test_volume(&mut self, root: File, rights: u32) {
        self.attach_volume(root, [0; 120], Box::new(move |_, _| Ok(rights)), false)
            .unwrap();
    }

    #[cfg(test)]
    pub(super) fn attach_test_apk_reader(&mut self, root: File) {
        self.attach_volume(root, [0; 120], Box::new(|_, _| Ok(u32::MAX)), true)
            .unwrap();
    }

    fn attach_volume(
        &mut self,
        root: File,
        filesystem: [u8; 120],
        policy: Policy,
        apk_reader: bool,
    ) -> io::Result<()> {
        let metadata = root.metadata()?;
        if self.volume.is_some() || !metadata.is_dir() || metadata.mode() & 0o7777 != 0o700 {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Identity::of(&root)?;
        self.volume = Some(Volume {
            root,
            credentials: Credentials::system(),
            scope: None,
            shared: None,
            locks: None,
            recovery: RefCell::default(),
            apk_reader,
            filesystem,
            policy,
            vectors: RefCell::default(),
        });
        Ok(())
    }
}

impl Descriptors {
    fn volume_file(&self, fd: i32, writable: bool) -> Option<Outcome<&FileResource>> {
        let descriptor = self.opened.get(&fd)?;
        let Content::File(resource) = &descriptor.content else {
            return None;
        };
        if !resource.in_volume() {
            return None;
        }
        let flags = descriptor.status_flags;
        Some(if flags & O_PATH != 0 || (writable && flags & 3 == 0) {
            Err(EBADF)
        } else {
            Ok(resource)
        })
    }

    /// An app maps its own files, as MappedByteBuffer does. The index of a
    /// SQLite log keeps its own rules.
    pub(super) fn data_mapping(&self, fd: i32) -> Option<MappingSource> {
        let resource = self.volume_file(fd, false)?.ok()?;
        let descriptor = &self.opened[&fd];
        let volume = self.volume_of(resource)?;
        if (volume.scope.is_none() && volume.shared.is_none())
            || !resource.private_regular()
            || descriptor.name.ends_with(b"-shm")
        {
            return None;
        }
        let identity = volume.identity(&resource.file).ok()?;
        volume.require(&identity.label, FILE, MAP).ok()?;
        Some(MappingSource::Data {
            file: Arc::clone(&resource.file),
            name: Arc::from(descriptor.name.as_slice()),
            access: descriptor.status_flags & 3,
        })
    }

    pub(super) fn volume_sync(&self, fd: i32) -> Option<i64> {
        let descriptor = self.opened.get(&fd)?;
        if let Content::File(resource) = &descriptor.content
            && let Some(Backing::SystemDirectory(directory)) = &resource.volume
        {
            return Some(settle(
                private_files::flush(directory)
                    .and_then(|()| private_files::flush(&resource.file))
                    .map(|()| 0)
                    .map_err(host),
            ));
        }
        Some(settle(self.volume_file(fd, false)?.and_then(|resource| {
            private_files::flush(&resource.file).map_err(host)?;
            Ok(0)
        })))
    }

    /// Write at the cursor, or at an offset that leaves it alone.
    pub(in crate::subsystems::linux) fn volume_write(
        &self,
        fd: i32,
        bytes: &[u8],
        offset: Option<u64>,
    ) -> Option<i64> {
        use std::{
            io::{Seek, Write},
            os::unix::fs::FileExt,
        };
        let resource = match self.volume_file(fd, true)? {
            Ok(resource) => resource,
            Err(errno) => return Some(errno),
        };
        let write = || {
            let mut file = &*resource.file;
            let append = self.opened[&fd].status_flags & O_APPEND != 0;
            let at = match (append, offset) {
                (true, _) => file.metadata().map_err(host)?.len(),
                (false, Some(offset)) => offset,
                (false, None) => file.stream_position().map_err(host)?,
            };
            if at.saturating_add(bytes.len() as u64) > MAX_FILE_SIZE {
                return Err(EFBIG);
            }
            let written = match offset {
                // Linux pwrite64 on O_APPEND appends without moving the
                // shared cursor. Darwin pwrite honors its explicit offset.
                // Keep the host append atomic. FILES excludes concurrent use
                // of this private open description, including guest dup aliases.
                Some(_) if append => {
                    let saved = file.stream_position().map_err(host)?;
                    let n = file.write(bytes).map_err(host)?;
                    file.seek(io::SeekFrom::Start(saved)).map_err(host)?;
                    Ok(n)
                }
                Some(offset) => file.write_at(bytes, offset),
                None => file.write(bytes),
            };
            written.map(|count| count as i64).map_err(host)
        };
        let outcome = settle(write());
        #[cfg(feature = "recovery-fault")]
        if outcome == 24 && bytes.len() == 24 {
            self.interrupt_recovery_frame(fd, offset);
        }
        if outcome > 0 {
            self.notify_file(&self.opened[&fd], inotify::MODIFY);
        }
        Some(outcome)
    }

    /// posix_fallocate of a data file of the app. `None` for the other files.
    pub(in crate::subsystems::linux) fn volume_allocate(
        &self,
        fd: i32,
        mode: u32,
        offset: i64,
        length: i64,
    ) -> Option<i64> {
        const ENOSPC: i64 = -28;
        const EOPNOTSUPP: i64 = -95;
        let resource = self.volume_file(fd, true)?.ok()?;
        let volume = self.volume_of(resource)?;
        volume.scope.as_ref()?;
        let allocate = || {
            let end = u64::try_from(offset)
                .ok()
                .zip(u64::try_from(length).ok().filter(|length| *length > 0))
                .and_then(|(offset, length)| offset.checked_add(length))
                .ok_or(EINVAL)?;
            if !resource.private_regular() {
                return Err(EINVAL);
            }
            if mode != 0 {
                return Err(EOPNOTSUPP);
            }
            if end > MAX_FILE_SIZE {
                return Err(EFBIG);
            }
            let _guard = volume.resize_guard(&resource.file)?;
            let size = resource.file.metadata().map_err(host)?.len();
            if end > size {
                let space = private_files::space(&volume.root).map_err(host)?;
                if end - size > space.available.saturating_mul(space.block) {
                    return Err(ENOSPC);
                }
                volume.recovery.borrow().allow_resize(&resource.file, end)?;
                resource.file.set_len(end).map_err(host)?;
                self.notify_file(&self.opened[&fd], inotify::MODIFY);
            }
            Ok(0)
        };
        Some(settle(allocate()))
    }

    /// Whether this process is an app with its own private directories.
    pub(in crate::subsystems::linux) fn has_app_volume(&self) -> bool {
        (self.volume.as_ref()).is_some_and(|volume| volume.scope.is_some())
    }

    pub(in crate::subsystems::linux) fn volume_truncate(
        &self,
        fd: i32,
        length: i64,
    ) -> Option<i64> {
        let resource = match self.volume_file(fd, true)? {
            Ok(resource) if resource.private_regular() => resource,
            Ok(_) => return Some(EINVAL),
            // A descriptor open only for reading.
            Err(_) if self.resource(fd).is_some() => return Some(EINVAL),
            Err(errno) => return Some(errno),
        };
        let truncate = || {
            let length = u64::try_from(length).map_err(|_| EINVAL)?;
            if length > MAX_FILE_SIZE {
                return Err(EFBIG);
            }
            let volume = self.volume_of(resource).ok_or(EIO)?;
            let _guard = volume.resize_guard(&resource.file)?;
            volume
                .recovery
                .borrow()
                .allow_resize(&resource.file, length)?;
            resource.file.set_len(length).map_err(host)?;
            Ok(0)
        };
        let outcome = settle(truncate());
        if outcome == 0 {
            self.notify_file(&self.opened[&fd], inotify::MODIFY);
        }
        Some(outcome)
    }

    /// F_SETLK, or F_GETLK when the caller only asks.
    pub(in crate::subsystems::linux) fn volume_lock(
        &self,
        fd: i32,
        lock: RecordLock,
        ask: bool,
    ) -> Option<Result<RecordLock, i64>> {
        let resource = match self.volume_file(fd, false)? {
            Ok(resource) => resource,
            Err(errno) => return Some(Err(errno)),
        };
        let access = self.opened[&fd].status_flags & 3;
        let refused = match lock.kind {
            LockKind::Shared => access == 1,
            LockKind::Exclusive => access == 0,
            LockKind::None => false,
        };
        let apply = || {
            if refused && !ask {
                return Err(EBADF);
            }
            let volume = self.volume_of(resource).ok_or(EIO)?;
            let identity = volume.identity(&resource.file)?;
            volume.require(&identity.label, FILE, LOCK)?;
            if ask {
                return lock.conflict(&resource.file).map_err(host);
            }
            lock.set(&resource.file).map_err(host)?;
            Ok(lock)
        };
        Some(apply())
    }

    /// Start the listing of a directory of the volume again.
    pub(super) fn volume_rewind(&mut self, fd: i32) -> Option<i64> {
        let descriptor = self.opened.get_mut(&fd)?;
        let Content::File(resource) = &descriptor.content else {
            return None;
        };
        let listing = resource
            .volume_listing()
            .filter(|_| !resource.private_regular())?;
        *listing.lock().unwrap_or_else(|e| e.into_inner()) = None;
        descriptor.offset = 0;
        Some(0)
    }
}

/// The names of an open directory, as they were when the listing started.
pub(super) fn listed(file: &File, listing: &Listing) -> Result<Listed, i64> {
    let mut listing = listing.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(snapshot) = listing.as_ref() {
        return Ok(snapshot.clone());
    }
    let mut names = private_files::entries(file).map_err(host)?;
    names.retain(|(name, _)| !is_deleted_name(name));
    let snapshot = Listed(Arc::new(names));
    *listing = Some(snapshot.clone());
    Ok(snapshot)
}

#[cfg(test)]
mod apk_tree_tests {
    use super::*;

    #[test]
    fn apk_tree_admits_only_the_native_library_layout() {
        let package: &[u8] =
            b"/data/app/~~AAAAAAAAAAAAAAAAAAAAAA==/dev.example.app-BBBBBBBBBBBBBBBBBBBBBB==";
        let join = |rest: &[u8]| [package, rest].concat();
        assert_eq!(published_apk_entry(package), Some(DIRECTORY));
        assert_eq!(published_apk_entry(&join(b"/base.apk")), Some(FILE));
        assert_eq!(published_apk_entry(&join(b"/lib")), Some(DIRECTORY));
        assert_eq!(published_apk_entry(&join(b"/lib/arm64")), Some(DIRECTORY));
        assert_eq!(
            published_apk_entry(&join(b"/lib/arm64/libx.so")),
            Some(FILE)
        );
        for other in [
            b"/oat".as_slice(),
            b"/lib/mips",
            b"/lib/arm64/libx.txt",
            b"/lib/arm64/sub/libx.so",
            b"/other.apk",
        ] {
            assert_eq!(published_apk_entry(&join(other)), None);
        }
        assert!(apk_tree_child(b"/data/app/vmdl1.tmp", b"lib"));
        assert!(apk_tree_child(b"/data/app/vmdl1.tmp/lib", b"arm64"));
        assert!(apk_tree_child(b"/data/app/vmdl1.tmp/lib/arm64", b"liba.so"));
        for (directory, name) in [
            (b"/data/app/vmdl1.tmp".as_slice(), b"oat".as_slice()),
            (b"/data/app/vmdl1.tmp/lib", b".."),
            (b"/data/app/vmdl1.tmp/lib/arm64", b"a/b.so"),
            (b"/data/app/vmdl1.tmp/lib/arm64", b"liba"),
        ] {
            assert!(!apk_tree_child(directory, name));
        }
    }
}

#[cfg(test)]
mod external_storage_tests {
    use super::external_storage;

    #[test]
    fn only_canonical_paths_below_the_external_mount_points_are_absent() {
        for path in [
            b"/sdcard".as_slice(),
            b"/sdcard/Android/data/org.example/files",
            b"/storage/emulated/0",
            b"/mnt/user/0",
        ] {
            assert!(external_storage(path), "{}", String::from_utf8_lossy(path));
        }
        for path in [
            b"/".as_slice(),
            b"/sdcardx",
            b"/storagex/a",
            b"/data/system",
            b"/sdcard/../data/system",
            b"/sdcard/./a",
            b"/sdcard//a",
            b"/storage/",
            b"/mnt/media_rw",
        ] {
            assert!(!external_storage(path), "{}", String::from_utf8_lossy(path));
        }
    }
}
